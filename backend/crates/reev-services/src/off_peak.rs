//! Off-peak (idle-time) tasks: domain types, server ticket client, sqlite repo and service, ported from
//! `offPeakTaskRepo.ts`, `offPeakServerClient.ts`, `offPeakTaskService.ts` and `shared/off-peak-types.ts`.
//! Synchronous. The sync loop is driven by the host: call `OffPeakService::run_sync_cycle` and re-arm after
//! the returned delay (the original's timer). Resident-execution ticket handover is not part of this file.
//! The repo uses its own sqlite file (the original shares tasks-index.sqlite with the scheduler); the
//! per-session title join is therefore not available (`sessionTitle` is never set).
use crate::oauth_providers::{HttpClient, HttpRequest};
use crate::{ServiceError, ServiceResult};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::{Arc, Mutex};

pub const SYNC_MIN_INTERVAL_MS: i64 = 5_000;
pub const SYNC_MAX_INTERVAL_MS: i64 = 5 * 60_000;
const SYNC_FAILURE_BASE_MS: i64 = 10_000;
pub const CLAIM_STALE_MS: i64 = 10 * 60_000;
pub const TICKET_EXPIRED_MARKER: &str = "off-peak-ticket-expired";
pub const TOOL_DENYLIST: &[&str] = &["OffPeakCreate", "Workflow", "CreateWorkflow", "AmendWorkflow", "ResumeWorkflowRun", "EvalWorkflowSnippet"];
pub const PROVIDER_ZAI: &str = "account:zai-offpeak-idle-plan";
pub const PROVIDER_BIGMODEL: &str = "account:bigmodel-offpeak-idle-plan";
const TERMINAL: &str = "'completed','failed','cancelled'";
const PERMISSION_MODES: &[&str] = &["default", "yolo", "guarded", "plan", "edit", "acceptEdits", "auto", "dontAsk", "bypassPermissions", "autoEdit", "build"];

pub fn is_terminal(status: &str) -> bool { matches!(status, "completed" | "failed" | "cancelled") }
pub fn provider_id_for_family(family: &str) -> &'static str { if family == "zai" { PROVIDER_ZAI } else { PROVIDER_BIGMODEL } }
pub fn is_ticket_expired_error(msg: &str) -> bool { msg.contains(TICKET_EXPIRED_MARKER) }

// ---------------------------------------------------------------- domain types
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OffPeakTask {
    pub off_peak_task_id: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub server_ticket_id: Option<String>,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub conversation_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub session_id: Option<String>,
    pub prompt: String,
    pub permission_mode: String,
    /// `{providerId, modelId, options?}`; absent = repair required (see `model_selection_issue`).
    #[serde(skip_serializing_if = "Option::is_none")] pub model_selection: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")] pub model_selection_issue: Option<Value>,
    pub workspace_key: String,
    pub workspace_path: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub workspace_identity: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub project_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub host_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub additional_directories: Option<Vec<String>>,
    pub status: String,
    pub queued_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")] pub started_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub ended_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub failure_reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub files_changed: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub settled_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub history_deleted_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub registered_at: Option<i64>,
    pub schedulable: bool,
    #[serde(skip_serializing_if = "Option::is_none")] pub queue_position: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub next_poll_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateParams {
    pub project_id: Option<String>,
    pub host_id: Option<String>,
    pub additional_directories: Option<Vec<String>>,
    pub title: String,
    pub prompt: String,
    pub permission_mode: String,
    pub model_selection: Value,
    pub workspace_path: String,
    pub workspace_identity: Option<String>,
    pub bound_session_id: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateParams {
    pub title: Option<String>,
    pub prompt: Option<String>,
    pub permission_mode: Option<String>,
    /// `Some(Value::Null)` = explicit clear, which is refused.
    pub model_selection: Option<Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CreateResult {
    Ok { task: OffPeakTask, ticket_initial_state: String, queue_position: Option<i64>, provider_name: String },
    Err { failure_stage: String, error_category: String, error_code: String, provider_name: String },
}
impl CreateResult {
    pub fn to_json(&self) -> Value {
        match self {
            Self::Ok { task, ticket_initial_state, queue_position, provider_name } => {
                let mut v = json!({"ok": true, "task": task, "ticketInitialState": ticket_initial_state, "providerName": provider_name});
                if let Some(p) = queue_position { v["queuePosition"] = json!(p); }
                v
            }
            Self::Err { failure_stage, error_category, error_code, provider_name } => json!({"ok": false, "failureStage": failure_stage, "errorCategory": error_category, "errorCode": error_code, "providerName": provider_name}),
        }
    }
}

pub fn workspace_key(path: &str, identity: Option<&str>) -> String {
    match identity.map(str::trim).filter(|s| !s.is_empty()) { Some(i) => i.to_string(), None => path.to_string() }
}

// ---------------------------------------------------------------- server client
#[derive(Debug, Clone, PartialEq)]
pub struct ServerError { pub message: String, pub http_status: u16, pub biz_code: Option<i64>, pub next_take_at: Option<i64>, pub request_id: Option<String> }
impl std::fmt::Display for ServerError { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(&self.message) } }

/// Errors out of the ticket API: typed server rejection, or transport/shape failure.
#[derive(Debug, Clone, PartialEq)]
pub enum ApiError { Server(ServerError), Network(String), InvalidResponse(String) }
impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self { Self::Server(e) => e.fmt(f), Self::Network(m) | Self::InvalidResponse(m) => f.write_str(m) }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeTicket { pub ticket_id: String, pub state: String, pub position: Option<i64>, pub next_poll_after_ms: Option<i64>, pub registered_at: i64 }
#[derive(Debug, Clone, PartialEq)]
pub struct TicketStatus { pub ticket_id: String, pub state: String, pub position: Option<i64>, pub active_deadline: Option<i64> }
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BatchStatus { pub next_poll_after_ms: Option<i64>, pub tickets: Vec<TicketStatus> }
#[derive(Debug, Clone, PartialEq)]
pub struct Availability { pub can_take_number: bool, pub next_take_at: Option<i64> }

/// The four ticket endpoints. `OffPeakHttpClient` is the real one; tests use a fake.
pub trait OffPeakApi: Send + Sync {
    fn availability(&self) -> Result<Availability, ApiError>;
    fn take_ticket(&self, task_id: &str) -> Result<TakeTicket, ApiError>;
    fn batch_status(&self, ticket_ids: &[String]) -> Result<BatchStatus, ApiError>;
    fn settle(&self, ticket_id: &str) -> Result<(), ApiError>;
}

#[derive(Debug, Clone)]
pub struct Credentials {
    pub jwt: String,
    pub coding_plan_api_key: String,
    /// "bigmodel-team" adds organization/project identity headers when both exist.
    pub kind: String,
    pub organization_id: Option<String>,
    pub project_id: Option<String>,
}

pub struct OffPeakHttpClient {
    pub http: Arc<dyn HttpClient>,
    pub origin: Box<dyn Fn() -> String + Send + Sync>,
    pub credentials: Box<dyn Fn() -> Result<Credentials, String> + Send + Sync>,
    pub extra_headers: Vec<(String, String)>,
    pub now: Box<dyn Fn() -> i64 + Send + Sync>,
}
const REQUEST_TIMEOUT_MS: u64 = 10_000;

impl OffPeakHttpClient {
    fn request(&self, method: &'static str, path: &str, body: Option<Value>) -> Result<Value, ApiError> {
        let c = (self.credentials)().map_err(ApiError::Network)?;
        let mut headers = self.extra_headers.clone();
        if body.is_some() { headers.push(("content-type".into(), "application/json".into())); }
        headers.push(("authorization".into(), format!("Bearer {}", c.jwt)));
        headers.push(("x-coding-plan-api-key".into(), c.coding_plan_api_key.clone()));
        if c.kind == "bigmodel-team" {
            let (o, p) = (c.organization_id.as_deref().unwrap_or("").trim(), c.project_id.as_deref().unwrap_or("").trim());
            if !o.is_empty() && !p.is_empty() {
                headers.push(("bigmodel-organization".into(), o.into()));
                headers.push(("bigmodel-project".into(), p.into()));
            }
        }
        let resp = self.http.send(HttpRequest { method, url: format!("{}/api/v1/off-peak{path}", (self.origin)()), headers, body: body.map(|b| b.to_string()), timeout_ms: REQUEST_TIMEOUT_MS }).map_err(ApiError::Network)?;
        let json: Value = if resp.body.is_empty() { json!({}) } else { serde_json::from_str(&resp.body).unwrap_or_else(|_| json!({})) };
        if !(200..300).contains(&resp.status) {
            let code = json["code"].as_i64();
            let msg = json["msg"].as_str().or(json["message"].as_str()).unwrap_or("");
            return Err(ApiError::Server(ServerError {
                message: format!("off-peak {path} failed: HTTP {}{}{}", resp.status, code.filter(|c| *c != 0).map(|c| format!(" code={c}")).unwrap_or_default(), if msg.is_empty() { String::new() } else { format!(" {msg}") }),
                http_status: resp.status,
                biz_code: code,
                next_take_at: json["next_take_at"].as_i64().or(json["data"]["next_take_at"].as_i64()),
                request_id: None,
            }));
        }
        // bare body or {code:0,data} envelope
        if json.get("data").is_some() && json["code"].as_i64() == Some(0) { return Ok(json["data"].clone()); }
        Ok(json)
    }
}

fn state_of(v: &Value) -> Result<String, ApiError> {
    match v.as_str() {
        Some(s @ ("queued" | "ready" | "active" | "expired" | "settled" | "not_found")) => Ok(s.into()),
        _ => Err(ApiError::InvalidResponse("bad ticket state".into())),
    }
}
fn pos_of(v: &Value) -> Result<Option<i64>, ApiError> {
    match v { Value::Null => Ok(None), n => n.as_i64().filter(|p| *p >= 0).map(Some).ok_or_else(|| ApiError::InvalidResponse("bad position".into())) }
}
fn poll_ms(v: &Value) -> Result<Option<i64>, ApiError> {
    match v { Value::Null => Ok(None), n => n.as_f64().filter(|p| *p >= 0.0).map(|p| Some((p * 1000.0) as i64)).ok_or_else(|| ApiError::InvalidResponse("bad next_poll_after".into())) }
}

impl OffPeakApi for OffPeakHttpClient {
    fn availability(&self) -> Result<Availability, ApiError> {
        let raw = self.request("GET", "/ticket/availability", None)?;
        let can = raw["can_take_number"].as_bool().ok_or_else(|| ApiError::InvalidResponse("can_take_number".into()))?;
        let next = raw["next_take_at"].as_i64().filter(|n| *n > 0);
        // contract: an unavailable snapshot must carry next_take_at, otherwise it is a failed query
        if !can && next.is_none() { return Err(ApiError::InvalidResponse("off-peak availability missing next_take_at while unavailable".into())); }
        Ok(Availability { can_take_number: can, next_take_at: next })
    }
    fn take_ticket(&self, task_id: &str) -> Result<TakeTicket, ApiError> {
        let raw = self.request("POST", "/ticket", Some(json!({"task_id": task_id})))?;
        let id = raw["ticket_id"].as_str().filter(|s| !s.is_empty()).ok_or_else(|| ApiError::InvalidResponse("ticket_id".into()))?;
        Ok(TakeTicket { ticket_id: id.into(), state: state_of(&raw["state"])?, position: pos_of(&raw["position"])?, next_poll_after_ms: poll_ms(&raw["next_poll_after"])?, registered_at: (self.now)() })
    }
    fn batch_status(&self, ticket_ids: &[String]) -> Result<BatchStatus, ApiError> {
        if ticket_ids.is_empty() { return Ok(BatchStatus::default()); }
        let limited: Vec<&String> = ticket_ids.iter().take(100).collect(); // contract cap
        let raw = self.request("POST", "/ticket/status", Some(json!({"ticket_ids": limited})))?;
        let mut tickets = vec![];
        for e in raw["tickets"].as_array().cloned().unwrap_or_default() {
            tickets.push(TicketStatus {
                ticket_id: e["ticket_id"].as_str().filter(|s| !s.is_empty()).ok_or_else(|| ApiError::InvalidResponse("ticket_id".into()))?.into(),
                state: state_of(&e["state"])?, position: pos_of(&e["position"])?, active_deadline: e["active_deadline"].as_i64(),
            });
        }
        Ok(BatchStatus { next_poll_after_ms: poll_ms(&raw["next_poll_after"])?, tickets })
    }
    fn settle(&self, ticket_id: &str) -> Result<(), ApiError> {
        let enc: String = ticket_id.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
        self.request("POST", &format!("/ticket/{enc}/settle"), None).map(|_| ())
    }
}

// ---------------------------------------------------------------- repo
pub struct OffPeakRepo { db: Mutex<Connection> }

const COLS: &str = "off_peak_task_id, server_ticket_id, title, conversation_id, session_id, prompt, permission_mode, model_selection, workspace_key, workspace_path, workspace_identity, project_id, host_id, additional_directories, status, queued_at, started_at, ended_at, failure_reason, files_changed, settled_at, history_deleted_at, registered_at, schedulable, queue_position, next_poll_at, created_at, updated_at";

fn row_to_task(r: &rusqlite::Row<'_>) -> rusqlite::Result<OffPeakTask> {
    let sel: Option<String> = r.get(7)?;
    let model_selection = sel.and_then(|s| serde_json::from_str::<Value>(&s).ok()).filter(|v| v["providerId"].is_string() && v["modelId"].is_string());
    let dirs: Option<String> = r.get(13)?;
    Ok(OffPeakTask {
        off_peak_task_id: r.get(0)?, server_ticket_id: r.get(1)?, title: r.get(2)?, conversation_id: r.get(3)?, session_id: r.get(4)?,
        prompt: r.get(5)?, permission_mode: r.get(6)?,
        model_selection_issue: model_selection.is_none().then(|| json!({"code": "repair-required"})),
        model_selection,
        workspace_key: r.get(8)?, workspace_path: r.get(9)?, workspace_identity: r.get(10)?, project_id: r.get(11)?, host_id: r.get(12)?,
        additional_directories: dirs.and_then(|d| serde_json::from_str(&d).ok()),
        status: r.get(14)?, queued_at: r.get(15)?, started_at: r.get(16)?, ended_at: r.get(17)?, failure_reason: r.get(18)?, files_changed: r.get(19)?,
        settled_at: r.get(20)?, history_deleted_at: r.get(21)?, registered_at: r.get(22)?, schedulable: r.get::<_, i64>(23)? == 1,
        queue_position: r.get(24)?, next_poll_at: r.get(25)?, created_at: r.get(26)?, updated_at: r.get(27)?,
    })
}
fn db_err(e: rusqlite::Error) -> ServiceError { ServiceError::Project(format!("offpeak.db: {e}")) }

#[derive(Default)]
pub struct CreateOptions { pub now: Option<i64>, pub off_peak_task_id: Option<String>, pub server_ticket_id: Option<String>, pub queue_position: Option<i64>, pub registered_at: Option<i64>, pub schedulable: bool }
#[derive(Default)]
pub struct SnapshotPatch { pub schedulable: Option<bool>, pub queue_position: Option<Option<i64>>, pub next_poll_at: Option<Option<i64>>, pub server_ticket_id: Option<String>, pub registered_at: Option<i64>, pub now: Option<i64> }

fn now_real() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }
fn new_id() -> String {
    let mut b = [0u8; 16];
    use rand::RngCore;
    rand::rngs::OsRng.fill_bytes(&mut b);
    format!("offpeak-{}", b.iter().map(|x| format!("{x:02x}")).collect::<String>())
}

impl OffPeakRepo {
    pub fn open(path: &Path) -> ServiceResult<Self> {
        if let Some(p) = path.parent() { std::fs::create_dir_all(p)?; }
        let c = Connection::open(path).map_err(db_err)?;
        Self::init(c)
    }
    pub fn open_in_memory() -> ServiceResult<Self> { Self::init(Connection::open_in_memory().map_err(db_err)?) }
    fn init(c: Connection) -> ServiceResult<Self> {
        c.execute_batch("PRAGMA busy_timeout=5000; PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;
            CREATE TABLE IF NOT EXISTS off_peak_tasks (
              off_peak_task_id TEXT PRIMARY KEY, server_ticket_id TEXT, title TEXT NOT NULL, conversation_id TEXT, session_id TEXT,
              prompt TEXT NOT NULL, permission_mode TEXT NOT NULL, model_selection TEXT,
              workspace_key TEXT NOT NULL, workspace_path TEXT NOT NULL, workspace_identity TEXT, project_id TEXT, host_id TEXT, additional_directories TEXT,
              status TEXT NOT NULL, queued_at INTEGER NOT NULL, started_at INTEGER, ended_at INTEGER, failure_reason TEXT, files_changed INTEGER,
              settled_at INTEGER, history_deleted_at INTEGER, registered_at INTEGER, schedulable INTEGER NOT NULL DEFAULT 0,
              queue_position INTEGER, next_poll_at INTEGER, claim_running INTEGER NOT NULL DEFAULT 0, claimed_at INTEGER,
              attempt_count INTEGER NOT NULL DEFAULT 0, last_error TEXT, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL);
            CREATE UNIQUE INDEX IF NOT EXISTS idx_off_peak_bound_active ON off_peak_tasks(workspace_key, session_id)
              WHERE session_id IS NOT NULL AND status NOT IN ('completed','failed','cancelled');").map_err(db_err)?;
        Ok(Self { db: Mutex::new(c) })
    }
    fn conn(&self) -> std::sync::MutexGuard<'_, Connection> { self.db.lock().unwrap_or_else(|e| e.into_inner()) }
    fn get_in(c: &Connection, id: &str) -> ServiceResult<Option<OffPeakTask>> {
        c.query_row(&format!("SELECT {COLS} FROM off_peak_tasks WHERE off_peak_task_id=?1"), [id], row_to_task).optional().map_err(db_err)
    }
    fn query(&self, sql: &str, p: impl rusqlite::Params) -> ServiceResult<Vec<OffPeakTask>> {
        let c = self.conn();
        let mut st = c.prepare(sql).map_err(db_err)?;
        let rows = st.query_map(p, row_to_task).map_err(db_err)?.collect::<Result<Vec<_>, _>>().map_err(db_err)?;
        Ok(rows)
    }
    /// True for the INSERT conflict on `idx_off_peak_bound_active` (concurrent double create).
    pub fn is_bound_conflict(e: &ServiceError) -> bool { matches!(e, ServiceError::Project(m) if m.contains("UNIQUE constraint failed") && m.contains("session_id")) }

    pub fn create(&self, p: &CreateParams, o: CreateOptions) -> ServiceResult<OffPeakTask> {
        let now = o.now.unwrap_or_else(now_real);
        let id = o.off_peak_task_id.unwrap_or_else(new_id);
        let sel = serde_json::to_string(&p.model_selection)?;
        let dirs = p.additional_directories.as_ref().map(serde_json::to_string).transpose()?;
        let key = workspace_key(&p.workspace_path, p.workspace_identity.as_deref());
        let c = self.conn();
        c.execute("INSERT INTO off_peak_tasks (off_peak_task_id, server_ticket_id, title, session_id, prompt, permission_mode, model_selection, workspace_key, workspace_path, workspace_identity, project_id, host_id, additional_directories, status, queued_at, registered_at, schedulable, queue_position, claim_running, attempt_count, created_at, updated_at)
            VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,'queued',?14,?15,?16,?17,0,0,?14,?14)",
            params![id, o.server_ticket_id, p.title, p.bound_session_id, p.prompt, p.permission_mode, sel, key, p.workspace_path, p.workspace_identity, p.project_id, p.host_id, dirs, now, o.registered_at, i64::from(o.schedulable), o.queue_position]).map_err(db_err)?;
        Ok(Self::get_in(&c, &id)?.expect("just inserted"))
    }
    pub fn list(&self, scope: Option<(&str, Option<&str>)>) -> ServiceResult<Vec<OffPeakTask>> {
        match scope {
            Some((path, ident)) => self.query(&format!("SELECT {COLS} FROM off_peak_tasks WHERE workspace_key=?1 ORDER BY created_at DESC"), [workspace_key(path, ident)]),
            None => self.query(&format!("SELECT {COLS} FROM off_peak_tasks ORDER BY created_at DESC"), []),
        }
    }
    pub fn get(&self, id: &str) -> ServiceResult<Option<OffPeakTask>> { Self::get_in(&self.conn(), id) }
    pub fn delete(&self, id: &str) -> ServiceResult<()> { self.conn().execute("DELETE FROM off_peak_tasks WHERE off_peak_task_id=?1", [id]).map_err(db_err)?; Ok(()) }
    pub fn mark_history_deleted(&self, id: &str, now: i64) -> ServiceResult<Option<OffPeakTask>> {
        let c = self.conn();
        c.execute("UPDATE off_peak_tasks SET history_deleted_at=COALESCE(history_deleted_at,?2), updated_at=CASE WHEN history_deleted_at IS NULL THEN ?2 ELSE updated_at END WHERE off_peak_task_id=?1 AND started_at IS NOT NULL", params![id, now]).map_err(db_err)?;
        Self::get_in(&c, id)
    }
    pub fn count_non_terminal(&self) -> ServiceResult<i64> { self.conn().query_row(&format!("SELECT COUNT(*) FROM off_peak_tasks WHERE status NOT IN ({TERMINAL})"), [], |r| r.get(0)).map_err(db_err) }
    pub fn count_active(&self) -> ServiceResult<i64> { self.conn().query_row("SELECT COUNT(*) FROM off_peak_tasks WHERE status='running'", [], |r| r.get(0)).map_err(db_err) }
    pub fn has_active_bound_task(&self, key: &str, session: &str) -> ServiceResult<bool> {
        self.conn().query_row(&format!("SELECT 1 FROM off_peak_tasks WHERE workspace_key=?1 AND session_id=?2 AND status NOT IN ({TERMINAL}) LIMIT 1"), params![key, session], |_| Ok(())).optional().map(|r| r.is_some()).map_err(db_err)
    }
    /// queued/paused only; an explicit null selection is refused (returns None).
    pub fn update_editable_fields(&self, id: &str, p: &UpdateParams, now: i64) -> ServiceResult<Option<OffPeakTask>> {
        let c = self.conn();
        let Some(row) = Self::get_in(&c, id)? else { return Ok(None) };
        if !matches!(row.status.as_str(), "queued" | "paused") || p.model_selection.as_ref().is_some_and(Value::is_null) { return Ok(None); }
        let sel = p.model_selection.clone().or(row.model_selection.clone()).ok_or_else(|| ServiceError::Project(format!("off-peak task has no valid ModelSelection: {id}")))?;
        c.execute("UPDATE off_peak_tasks SET title=?2, prompt=?3, permission_mode=?4, model_selection=?5, updated_at=?6 WHERE off_peak_task_id=?1",
            params![id, p.title.clone().unwrap_or(row.title), p.prompt.clone().unwrap_or(row.prompt), p.permission_mode.clone().unwrap_or(row.permission_mode), serde_json::to_string(&sel)?, now]).map_err(db_err)?;
        Self::get_in(&c, id)
    }
    /// Registry change invalidated the saved selection: keep the task, clear the selection, stop scheduling it.
    pub fn invalidate_model_selection(&self, id: &str, now: i64) -> ServiceResult<Option<OffPeakTask>> {
        let c = self.conn();
        c.execute("UPDATE off_peak_tasks SET model_selection=NULL, schedulable=0, updated_at=?2 WHERE off_peak_task_id=?1", params![id, now]).map_err(db_err)?;
        Self::get_in(&c, id)
    }
    pub fn update_scheduling_snapshot(&self, id: &str, p: SnapshotPatch) -> ServiceResult<()> {
        let c = self.conn();
        let Some(row) = Self::get_in(&c, id)? else { return Ok(()) };
        c.execute("UPDATE off_peak_tasks SET schedulable=?2, queue_position=?3, next_poll_at=?4, server_ticket_id=?5, registered_at=?6, updated_at=?7 WHERE off_peak_task_id=?1",
            params![id, p.schedulable.map_or(i64::from(row.schedulable), i64::from), p.queue_position.unwrap_or(row.queue_position), p.next_poll_at.unwrap_or(row.next_poll_at), p.server_ticket_id.or(row.server_ticket_id), p.registered_at.or(row.registered_at), p.now.unwrap_or_else(now_real)]).map_err(db_err)?;
        Ok(())
    }
    /// Single-flight claim of dispatchable tasks (queued + schedulable, no claim in flight), FIFO by queuedAt.
    /// Also reclaims stale claims.
    pub fn claim_due(&self, now: i64) -> ServiceResult<Vec<OffPeakTask>> {
        let mut c = self.conn();
        let tx = c.transaction().map_err(db_err)?;
        tx.execute("UPDATE off_peak_tasks SET claim_running=0, claimed_at=NULL WHERE claim_running=1 AND claimed_at IS NOT NULL AND claimed_at<=?1", [now - CLAIM_STALE_MS]).map_err(db_err)?;
        let due: Vec<OffPeakTask> = {
            let mut st = tx.prepare(&format!("SELECT {COLS} FROM off_peak_tasks WHERE status='queued' AND schedulable=1 AND claim_running=0 AND model_selection IS NOT NULL ORDER BY queued_at ASC, created_at ASC")).map_err(db_err)?;
            let rows = st.query_map([], row_to_task).map_err(db_err)?.collect::<Result<Vec<_>, _>>().map_err(db_err)?;
            rows
        };
        let mut claimed = vec![];
        for t in due {
            if tx.execute("UPDATE off_peak_tasks SET claim_running=1, claimed_at=?2, updated_at=?2 WHERE off_peak_task_id=?1 AND claim_running=0", params![t.off_peak_task_id, now]).map_err(db_err)? == 1 { claimed.push(t); }
        }
        tx.commit().map_err(db_err)?;
        Ok(claimed)
    }
    /// The rows `claim_due` would take right now, without taking them. The dispatcher reads this first, so a
    /// due task it cannot start is reported instead of silently left behind.
    pub fn list_due(&self) -> ServiceResult<Vec<OffPeakTask>> {
        self.query(&format!("SELECT {COLS} FROM off_peak_tasks WHERE status='queued' AND schedulable=1 AND claim_running=0 AND model_selection IS NOT NULL ORDER BY queued_at ASC, created_at ASC"), [])
    }
    /// `(attempt_count, last_error)` for one row: what dispatch has recorded against it. Kept off
    /// `OffPeakTask` because nothing outside dispatch reads it.
    pub fn dispatch_state(&self, id: &str) -> ServiceResult<Option<(i64, Option<String>)>> {
        self.conn()
            .query_row("SELECT attempt_count, last_error FROM off_peak_tasks WHERE off_peak_task_id=?1", [id], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?))
            })
            .optional()
            .map_err(db_err)
    }
    /// queued -> running (a paused race voids the dispatch: None). Keeps the first segment's startedAt.
    pub fn mark_running(&self, id: &str, started_at: i64, conversation_id: Option<&str>, session_id: Option<&str>, server_ticket_id: Option<&str>) -> ServiceResult<Option<OffPeakTask>> {
        let c = self.conn();
        let n = c.execute("UPDATE off_peak_tasks SET status='running', started_at=COALESCE(started_at,?2), conversation_id=COALESCE(?3,conversation_id), session_id=COALESCE(?4,session_id), server_ticket_id=COALESCE(?5,server_ticket_id), claim_running=0, claimed_at=NULL, last_error=NULL, updated_at=?2 WHERE off_peak_task_id=?1 AND status='queued'", params![id, started_at, conversation_id, session_id, server_ticket_id]).map_err(db_err)?;
        if n != 1 { return Ok(None); }
        Self::get_in(&c, id)
    }
    /// Terminal states never transition out: a second call returns None.
    /// The running task bound to a conversation, if any. This is the key a finished turn comes back with:
    /// `mark_running` stored the conversation id when the run started, so the run's end can find its row
    /// without a second index and without the engine knowing anything about tasks.
    pub fn find_running_by_conversation(&self, conversation_id: &str) -> ServiceResult<Option<OffPeakTask>> {
        Ok(self.query(&format!("SELECT {COLS} FROM off_peak_tasks WHERE status='running' AND conversation_id=?1 LIMIT 1"), [conversation_id])?.into_iter().next())
    }
    pub fn mark_terminal(&self, id: &str, status: &str, ended_at: i64, failure_reason: Option<&str>, files_changed: Option<i64>, dispatch_error: Option<&str>) -> ServiceResult<Option<OffPeakTask>> {
        if !is_terminal(status) { return Err(ServiceError::Invalid("not a terminal status".into())); }
        let c = self.conn();
        let n = c.execute(&format!("UPDATE off_peak_tasks SET status=?2, ended_at=?3, failure_reason=?4, files_changed=COALESCE(?5,files_changed), attempt_count=attempt_count+?6, last_error=COALESCE(?7,last_error), schedulable=0, claim_running=0, claimed_at=NULL, updated_at=?3 WHERE off_peak_task_id=?1 AND status NOT IN ({TERMINAL})"),
            params![id, status, ended_at, failure_reason, files_changed, i64::from(dispatch_error.is_some()), dispatch_error]).map_err(db_err)?;
        if n != 1 { return Ok(None); }
        Self::get_in(&c, id)
    }
    /// queued <-> paused; a task with a dispatch in flight cannot be paused.
    pub fn set_paused(&self, id: &str, paused: bool, now: i64) -> ServiceResult<Option<OffPeakTask>> {
        let c = self.conn();
        let (to, from) = if paused { ("paused", "queued") } else { ("queued", "paused") };
        let n = c.execute("UPDATE off_peak_tasks SET status=?2, updated_at=?4 WHERE off_peak_task_id=?1 AND status=?3 AND claim_running=0", params![id, to, from, now]).map_err(db_err)?;
        if n != 1 { return Ok(None); }
        Self::get_in(&c, id)
    }
    pub fn release_claim(&self, id: &str, error: Option<&str>, now: i64) -> ServiceResult<()> {
        self.conn().execute("UPDATE off_peak_tasks SET claim_running=0, claimed_at=NULL, attempt_count=attempt_count+?2, last_error=COALESCE(?3,last_error), updated_at=?4 WHERE off_peak_task_id=?1 AND claim_running=1", params![id, i64::from(error.is_some()), error, now]).map_err(db_err)?;
        Ok(())
    }
    /// Startup recovery: a `running` task left by a dead process goes back to queued (session kept for resume).
    pub fn recover_interrupted(&self, now: i64) -> ServiceResult<usize> {
        let c = self.conn();
        let n = c.execute("UPDATE off_peak_tasks SET status='queued', claim_running=0, claimed_at=NULL, updated_at=?1 WHERE status='running'", [now]).map_err(db_err)?;
        c.execute("UPDATE off_peak_tasks SET claim_running=0, claimed_at=NULL, updated_at=?1 WHERE claim_running=1 AND claimed_at IS NOT NULL AND claimed_at<=?2", params![now, now - CLAIM_STALE_MS]).map_err(db_err)?;
        Ok(n)
    }
    /// Ticket expired mid-run: back to queued, not schedulable, position cleared.
    pub fn requeue_for_continuation(&self, id: &str, now: i64) -> ServiceResult<Option<OffPeakTask>> {
        let c = self.conn();
        let n = c.execute("UPDATE off_peak_tasks SET status='queued', schedulable=0, queue_position=NULL, claim_running=0, claimed_at=NULL, updated_at=?2 WHERE off_peak_task_id=?1 AND status='running'", params![id, now]).map_err(db_err)?;
        if n != 1 { return Ok(None); }
        Self::get_in(&c, id)
    }
    pub fn list_non_terminal(&self) -> ServiceResult<Vec<OffPeakTask>> { self.query(&format!("SELECT {COLS} FROM off_peak_tasks WHERE status NOT IN ({TERMINAL}) ORDER BY queued_at ASC"), []) }
    pub fn mark_settled(&self, id: &str, at: i64) -> ServiceResult<()> {
        self.conn().execute(&format!("UPDATE off_peak_tasks SET settled_at=?2, updated_at=?2 WHERE off_peak_task_id=?1 AND status IN ({TERMINAL})"), params![id, at]).map_err(db_err)?;
        Ok(())
    }
    pub fn list_unsettled_terminal(&self) -> ServiceResult<Vec<OffPeakTask>> { self.query(&format!("SELECT {COLS} FROM off_peak_tasks WHERE status IN ({TERMINAL}) AND settled_at IS NULL ORDER BY ended_at ASC"), []) }
}

// ---------------------------------------------------------------- service
pub fn classify_create_failure(err: Option<&ApiError>, stage: &str) -> (String, String, String) {
    let (mut cat, mut code) = ("unknown".to_string(), String::new());
    match stage {
        "client_validation" => cat = "client_validation".into(),
        "local_persist" => cat = "local_persist".into(),
        _ => match err {
            Some(ApiError::Server(e)) => {
                code = e.biz_code.map(|c| c.to_string()).unwrap_or_default();
                if e.biz_code == Some(3101) { cat = "eligibility_3101".into(); } else if e.biz_code == Some(3103) { cat = "quota_3103".into(); }
            }
            Some(ApiError::InvalidResponse(_)) => cat = "invalid_response".into(),
            _ => cat = "network".into(),
        },
    }
    (stage.to_string(), cat, code)
}

pub type ResolveSelection = Box<dyn Fn(Option<&str>, Option<&str>) -> Result<Value, String> + Send + Sync>;

pub struct OffPeakDeps {
    pub repo: Arc<OffPeakRepo>,
    pub api: Arc<dyn OffPeakApi>,
    /// (modelId, reasoningLevel) -> validated `{providerId, modelId, options?}` against the live registry.
    pub resolve_model_selection: ResolveSelection,
    pub provider_name: Box<dyn Fn() -> String + Send + Sync>,
    pub request_scheduler_wake: Option<Box<dyn Fn() + Send + Sync>>,
    /// Stop the agent loop of a running task (conversationId, workspacePath).
    pub stop_running_task: Option<Box<dyn Fn(&str, &str) + Send + Sync>>,
    pub on_tasks_changed: Option<Box<dyn Fn() + Send + Sync>>,
    pub now: Box<dyn Fn() -> i64 + Send + Sync>,
}

pub struct OffPeakService { d: OffPeakDeps, failures: Mutex<u32> }

impl OffPeakService {
    pub fn new(d: OffPeakDeps) -> Self { Self { d, failures: Mutex::new(0) } }
    fn now(&self) -> i64 { (self.d.now)() }
    fn changed(&self) { if let Some(f) = &self.d.on_tasks_changed { f() } }
    fn wake(&self) { if let Some(f) = &self.d.request_scheduler_wake { f() } }
    pub fn repo(&self) -> &OffPeakRepo { &self.d.repo }
    pub fn take_number_availability(&self) -> Result<Availability, ApiError> { self.d.api.availability() }

    /// Create = take a ticket first, persist only on success. Failures return stable categories, never raw errors.
    pub fn create_task(&self, params: CreateParams) -> CreateResult {
        let provider_name = (self.d.provider_name)();
        let fail = |stage: &str, err: Option<&ApiError>| { let (s, c, k) = classify_create_failure(err, stage); CreateResult::Err { failure_stage: s, error_category: c, error_code: k, provider_name: provider_name.clone() } };
        let valid = !params.title.trim().is_empty() && !params.prompt.trim().is_empty()
            && (params.project_id.as_deref().is_some_and(|p| !p.trim().is_empty()) || !params.workspace_path.trim().is_empty())
            && PERMISSION_MODES.contains(&params.permission_mode.as_str());
        if !valid { return fail("client_validation", None); }
        let sel = match (self.d.resolve_model_selection)(params.model_selection["modelId"].as_str(), params.model_selection["options"]["reasoningLevel"].as_str()) {
            Ok(s) => s, Err(_) => return fail("client_validation", None),
        };
        let mut p = params;
        p.model_selection = sel;
        let bound = |code: &str| CreateResult::Err { failure_stage: "client_validation".into(), error_category: "client_validation".into(), error_code: code.into(), provider_name: provider_name.clone() };
        if let Some(sid) = &p.bound_session_id {
            if self.d.repo.has_active_bound_task(&workspace_key(&p.workspace_path, p.workspace_identity.as_deref()), sid).unwrap_or(false) { return bound("session_bound"); }
        }
        let id = new_id();
        let ticket = match self.d.api.take_ticket(&id) { Ok(t) => t, Err(e) => return fail("ticket_request", Some(&e)) };
        let created = self.d.repo.create(&p, CreateOptions { off_peak_task_id: Some(id.clone()), server_ticket_id: Some(ticket.ticket_id.clone()), registered_at: Some(ticket.registered_at), queue_position: ticket.position, schedulable: ticket.state == "ready", now: Some(self.now()) });
        let created = match created {
            Ok(t) => t,
            Err(e) if OffPeakRepo::is_bound_conflict(&e) => return bound("session_bound"), // the ticket expires server-side
            Err(_) => return fail("local_persist", None),
        };
        if let Some(ms) = ticket.next_poll_after_ms {
            let _ = self.d.repo.update_scheduling_snapshot(&id, SnapshotPatch { next_poll_at: Some(Some(self.now() + ms)), now: Some(self.now()), ..Default::default() });
        }
        self.changed();
        if ticket.state == "ready" { self.wake(); }
        CreateResult::Ok { task: self.d.repo.get(&id).ok().flatten().unwrap_or(created), ticket_initial_state: ticket.state, queue_position: ticket.position, provider_name }
    }

    /// Cancel: persist the terminal state first (so a late loop write is dropped), then stop the loop and settle.
    pub fn cancel_task(&self, id: &str) -> ServiceResult<Option<OffPeakTask>> {
        let Some(existing) = self.d.repo.get(id)? else { return Ok(None) };
        if is_terminal(&existing.status) { return Ok(Some(existing)); }
        let Some(cancelled) = self.d.repo.mark_terminal(id, "cancelled", self.now(), None, None, None)? else { return self.d.repo.get(id) };
        if existing.status == "running" {
            if let (Some(c), Some(stop)) = (&existing.conversation_id, &self.d.stop_running_task) { stop(c, &existing.workspace_path); }
        }
        self.changed();
        self.settle_one(&cancelled);
        Ok(Some(cancelled))
    }
    pub fn pause_task(&self, id: &str) -> ServiceResult<Option<OffPeakTask>> {
        let t = self.d.repo.set_paused(id, true, self.now())?;
        if t.is_some() { self.changed(); }
        Ok(t)
    }
    /// Continue: a live ticket resumes for free; a dead/missing ticket is re-taken (explicit user action costs quota).
    pub fn continue_task(&self, id: &str) -> ServiceResult<Option<OffPeakTask>> {
        let Some(resumed) = self.d.repo.set_paused(id, false, self.now())? else { return Ok(None) };
        let mut alive = false;
        if let Some(tid) = &resumed.server_ticket_id {
            match self.d.api.batch_status(std::slice::from_ref(tid)) {
                Ok(s) => {
                    // match by ticket id, never tickets[0]
                    let e = s.tickets.iter().find(|t| &t.ticket_id == tid);
                    alive = e.is_some_and(|e| e.state != "expired" && e.state != "not_found");
                    if let (Some(e), true) = (e, alive) {
                        self.d.repo.update_scheduling_snapshot(id, SnapshotPatch { schedulable: Some(e.state == "ready"), queue_position: Some(e.position), now: Some(self.now()), ..Default::default() })?;
                    }
                }
                Err(_) => alive = true, // a failed status check must not burn a ticket; the sync loop settles it
            }
        }
        if !alive { self.retake_ticket(id); }
        self.changed();
        self.d.repo.get(id)
    }
    pub fn delete_task(&self, id: &str) -> ServiceResult<()> {
        let Some(t) = self.d.repo.get(id)? else { return Ok(()) };
        if !is_terminal(&t.status) { self.cancel_task(id)?; }
        self.d.repo.delete(id)?;
        self.changed();
        Ok(())
    }
    pub fn delete_history(&self, id: &str) -> ServiceResult<Option<OffPeakTask>> {
        let t = self.d.repo.mark_history_deleted(id, self.now())?;
        if t.is_some() { self.changed(); }
        Ok(t)
    }
    pub fn update_task(&self, id: &str, p: UpdateParams) -> ServiceResult<Option<OffPeakTask>> {
        let Some(existing) = self.d.repo.get(id)? else { return Ok(None) };
        if !matches!(existing.status.as_str(), "queued" | "paused") || p.model_selection.as_ref().is_some_and(Value::is_null) { return Ok(None); }
        let Some(candidate) = p.model_selection.clone().or(existing.model_selection.clone()) else { return Ok(None) };
        let Ok(sel) = (self.d.resolve_model_selection)(candidate["modelId"].as_str(), candidate["options"]["reasoningLevel"].as_str()) else { return Ok(None) };
        let t = self.d.repo.update_editable_fields(id, &UpdateParams { model_selection: Some(sel), ..p }, self.now())?;
        if t.is_some() { self.changed(); }
        Ok(t)
    }
    /// Tasks whose saved selection no longer resolves keep their row but lose the selection and scheduling.
    fn project_issues(&self, tasks: Vec<OffPeakTask>) -> Vec<OffPeakTask> {
        tasks.into_iter().map(|mut t| {
            if let Some(s) = &t.model_selection {
                let ok = (self.d.resolve_model_selection)(s["modelId"].as_str(), s["options"]["reasoningLevel"].as_str()).is_ok_and(|r| r["providerId"] == s["providerId"] && r["modelId"] == s["modelId"]);
                if !ok { t.model_selection_issue = Some(json!({"code": "repair-required", "legacyModelId": s["modelId"], "legacyReasoningLevel": s["options"]["reasoningLevel"]})); t.model_selection = None; t.schedulable = false; }
            }
            t
        }).collect()
    }
    pub fn list(&self) -> ServiceResult<Vec<OffPeakTask>> { Ok(self.project_issues(self.d.repo.list(None)?)) }
    pub fn get(&self, id: &str) -> ServiceResult<Option<OffPeakTask>> { Ok(self.d.repo.get(id)?.map(|t| self.project_issues(vec![t]).remove(0))) }

    /// Ticket expired during a run: requeue and take a new ticket for the same task id.
    pub fn handle_ticket_expired_during_run(&self, id: &str) -> ServiceResult<()> {
        if self.d.repo.requeue_for_continuation(id, self.now())?.is_none() { return Ok(()); }
        self.retake_ticket(id);
        self.changed();
        Ok(())
    }
    /// Same task id, new ticket. A failure leaves the task queued; the next sync cycle retries.
    fn retake_ticket(&self, id: &str) {
        let Ok(t) = self.d.api.take_ticket(id) else { return };
        match self.d.repo.get(id) {
            Ok(Some(task)) if !is_terminal(&task.status) => {
                let _ = self.d.repo.update_scheduling_snapshot(id, SnapshotPatch { server_ticket_id: Some(t.ticket_id), registered_at: Some(t.registered_at), schedulable: Some(t.state == "ready"), queue_position: Some(t.position), next_poll_at: t.next_poll_after_ms.map(|ms| Some(self.now() + ms)), now: Some(self.now()) });
                if t.state == "ready" { self.wake(); }
            }
            _ => {} // task gone/terminal: the fresh ticket just expires server-side
        }
    }

    /// One poll: settle outbox, re-take missing tickets, batch status -> snapshot. Returns the delay (ms)
    /// before the next cycle, or None when there is nothing left to watch (re-arm on create/continue).
    pub fn run_sync_cycle(&self) -> Option<i64> {
        let res: ServiceResult<Option<i64>> = (|| {
            for t in self.d.repo.list_unsettled_terminal()? { self.settle_one(&t); }
            let non_terminal = self.project_issues(self.d.repo.list_non_terminal()?);
            for t in &non_terminal { if t.server_ticket_id.is_none() && t.status == "queued" { self.retake_ticket(&t.off_peak_task_id); } }
            if non_terminal.is_empty() { return Ok(None); }
            let with: Vec<&OffPeakTask> = non_terminal.iter().filter(|t| t.server_ticket_id.is_some()).collect();
            if with.is_empty() { return Ok(Some(SYNC_MIN_INTERVAL_MS)); }
            let ids: Vec<String> = with.iter().map(|t| t.server_ticket_id.clone().unwrap()).collect();
            let st = self.d.api.batch_status(&ids).map_err(|e| ServiceError::Project(format!("offpeak.sync: {e}")))?;
            let mut any = false;
            for t in with {
                if let Some(e) = st.tickets.iter().find(|e| Some(&e.ticket_id) == t.server_ticket_id.as_ref()) { any = self.apply_ticket_status(t, &e.state, e.position)? || any; }
            }
            if any { self.wake(); }
            self.changed();
            Ok(Some(st.next_poll_after_ms.unwrap_or(SYNC_MIN_INTERVAL_MS)))
        })();
        let mut f = self.failures.lock().unwrap_or_else(|e| e.into_inner());
        let next = match res {
            Ok(None) => { *f = 0; return None; }
            Ok(Some(d)) => { *f = 0; d }
            Err(_) => { *f += 1; (SYNC_FAILURE_BASE_MS * 2i64.pow((*f - 1).min(20))).min(SYNC_MAX_INTERVAL_MS) }
        };
        Some(next.clamp(SYNC_MIN_INTERVAL_MS, SYNC_MAX_INTERVAL_MS))
    }

    /// Server ticket axis -> local snapshot. Returns whether the task became dispatchable.
    fn apply_ticket_status(&self, t: &OffPeakTask, state: &str, pos: Option<i64>) -> ServiceResult<bool> {
        let now = self.now();
        let id = &t.off_peak_task_id;
        match state {
            "ready" => {
                let became = !t.schedulable && t.status == "queued";
                self.d.repo.update_scheduling_snapshot(id, SnapshotPatch { schedulable: Some(true), queue_position: Some(pos), next_poll_at: Some(Some(now + SYNC_MIN_INTERVAL_MS)), now: Some(now), ..Default::default() })?;
                Ok(became)
            }
            "queued" => { self.d.repo.update_scheduling_snapshot(id, SnapshotPatch { schedulable: Some(false), queue_position: Some(pos), now: Some(now), ..Default::default() })?; Ok(false) }
            "active" => { self.d.repo.update_scheduling_snapshot(id, SnapshotPatch { queue_position: Some(None), now: Some(now), ..Default::default() })?; Ok(false) }
            "expired" => {
                // queued tickets that died are re-taken; paused waits for a manual Continue; running 3h expiry
                // comes through handle_ticket_expired_during_run
                if t.status == "queued" {
                    self.d.repo.update_scheduling_snapshot(id, SnapshotPatch { schedulable: Some(false), queue_position: Some(None), now: Some(now), ..Default::default() })?;
                    self.retake_ticket(id);
                }
                Ok(false)
            }
            _ => Ok(false),
        }
    }

    /// Idempotent settle; 4xx counts as acked, network/5xx stays in the outbox for the next cycle.
    fn settle_one(&self, t: &OffPeakTask) {
        let Some(tid) = &t.server_ticket_id else { let _ = self.d.repo.mark_settled(&t.off_peak_task_id, self.now()); return };
        match self.d.api.settle(tid) {
            Ok(()) => { let _ = self.d.repo.mark_settled(&t.off_peak_task_id, self.now()); }
            Err(ApiError::Server(e)) if e.http_status < 500 => { let _ = self.d.repo.mark_settled(&t.off_peak_task_id, self.now()); }
            Err(_) => {}
        }
    }
}
