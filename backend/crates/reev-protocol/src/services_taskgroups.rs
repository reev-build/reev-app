//! `task-groups` channel: adapter over `reev_data::taskgroups` (task-groups/index.ts + node.ts wiring).
//! Commands: read, save, ungroup, move, admit. After every write the host broadcasts `state:task-groups`.
use crate::services::ServiceRegistry;
use crate::services_backend::FnChannel;
use reev_data::taskgroups::*;
use reev_data::DataError;
use reev_services::project::ProjectService;
use reev_services::ServiceError;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const COMMANDS: &[&str] = &["read", "save", "ungroup", "move", "admit"];

fn bad<T>(m: &str) -> Result<T, ServiceError> {
    Err(ServiceError::Invalid(m.to_string()))
}
fn de(e: DataError) -> ServiceError {
    match e {
        DataError::Rule(m) if m.starts_with("task-group.") => ServiceError::Project(m),
        DataError::Rule(m) => ServiceError::Invalid(m),
        o => ServiceError::Db(o.to_string()),
    }
}
fn strict(o: &serde_json::Map<String, Value>, allowed: &[&str]) -> Result<(), ServiceError> {
    match o.keys().find(|k| !allowed.contains(&k.as_str())) {
        Some(k) => bad(&format!("unrecognized key {k}")),
        None => Ok(()),
    }
}
fn nonempty(v: &Value, what: &str) -> Result<String, ServiceError> {
    match v.as_str() {
        Some(s) if !s.is_empty() => Ok(s.to_string()),
        _ => bad(&format!("{what} must be a non-empty string")),
    }
}
fn opt_str(o: &serde_json::Map<String, Value>, k: &str) -> Result<Option<String>, ServiceError> {
    match o.get(k) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        _ => bad(&format!("{k} must be a string")),
    }
}
/// zod `taskSchema`: strict, host id must match the workspace identity's remote host id.
fn parse_task(v: &Value) -> Result<GroupTaskRef, ServiceError> {
    let o = v.as_object().ok_or_else(|| ServiceError::Invalid("task must be an object".into()))?;
    strict(o, &["hostId", "workspacePath", "workspaceIdentity", "taskId"])?;
    let ident = opt_str(o, "workspaceIdentity")?.map(|s| reev_data::identity::js_trim(&s).to_string());
    if ident.as_deref() == Some("") {
        return bad("workspaceIdentity must not be empty");
    }
    let t = GroupTaskRef {
        host_id: nonempty(o.get("hostId").unwrap_or(&Value::Null), "hostId")?,
        workspace_path: nonempty(o.get("workspacePath").unwrap_or(&Value::Null), "workspacePath")?,
        workspace_identity: ident,
        task_id: nonempty(o.get("taskId").unwrap_or(&Value::Null), "taskId")?,
    };
    let host = reev_data::identity::remote_host_id_from_workspace_identity(t.workspace_identity.as_deref().unwrap_or("")).unwrap_or_else(|| "local".into());
    if host != t.host_id {
        return bad("task-group.host-identity-mismatch");
    }
    Ok(t)
}
fn parse_node(v: &Value) -> Result<GroupNode, ServiceError> {
    let o = v.as_object().ok_or_else(|| ServiceError::Invalid("node must be an object".into()))?;
    match o.get("type").and_then(Value::as_str) {
        Some("group") => {
            strict(o, &["type", "groupId"])?;
            Ok(GroupNode::Group(nonempty(o.get("groupId").unwrap_or(&Value::Null), "groupId")?))
        }
        Some("task") => {
            strict(o, &["type", "task"])?;
            Ok(GroupNode::Task(parse_task(o.get("task").unwrap_or(&Value::Null))?))
        }
        _ => bad("invalid node type"),
    }
}
fn nullable_id(o: &serde_json::Map<String, Value>, k: &str) -> Result<Option<String>, ServiceError> {
    match o.get(k) {
        Some(Value::Null) => Ok(None),
        Some(v) => Ok(Some(nonempty(v, k)?)),
        None => bad(&format!("{k} is required")),
    }
}

pub struct TaskGroupsHost {
    db_path: PathBuf,
    projects: ProjectService,
}
struct Hooks<'a> {
    projects: &'a ProjectService,
    emit: &'a dyn Fn(&str, &str, Value),
}
impl ServiceHost for Hooks<'_> {
    fn resolve_tasks(&self, refs: &[GroupTaskRef]) -> reev_data::Result<Vec<GroupTaskFact>> {
        if refs.is_empty() {
            return Ok(vec![]);
        }
        let mut out = vec![];
        let mut hosts: Vec<&str> = refs.iter().map(|r| r.host_id.as_str()).collect();
        hosts.sort();
        hosts.dedup();
        for host in hosts {
            // The project service only reads its own host's authoritative directory.
            let tree = match self.projects.read_tree(&json!({"hostId": host, "includeDeletedTasks": true})) {
                Ok(t) => t,
                Err(_) => continue,
            };
            let mut facts: Vec<(String, GroupTaskRef, bool, bool, Option<String>, Option<String>, Option<i64>)> = vec![];
            for (arr, deleted) in [(tree.get("tasks"), false), (tree.get("deletedTasks"), true)] {
                for t in arr.and_then(Value::as_array).into_iter().flatten() {
                    let s = |k: &str| t.get(k).and_then(Value::as_str).map(String::from);
                    let (Some(p), Some(id)) = (s("workspacePath"), s("taskId")) else { continue };
                    let r = GroupTaskRef { host_id: s("hostId").unwrap_or_else(|| host.to_string()), workspace_path: p, workspace_identity: s("workspaceIdentity"), task_id: id };
                    facts.push((group_task_key(&r), r, deleted || t.get("deleted").and_then(Value::as_bool) == Some(true), t.get("archived").and_then(Value::as_bool) == Some(true), s("cronAutomationId"), s("offPeakTaskId"), t.get("createdAt").and_then(Value::as_i64)));
                }
            }
            for r in refs.iter().filter(|r| r.host_id == host) {
                let k = group_task_key(r);
                // deleted entries win over live ones (they overwrite in the original's Map)
                let hit = facts.iter().rev().find(|f| f.0 == k && f.1.host_id == r.host_id && f.1.workspace_path == r.workspace_path);
                if let Some((_, _, deleted, archived, cron, off, created)) = hit {
                    out.push(GroupTaskFact { task: r.clone(), cron_automation_id: cron.clone(), off_peak_task_id: off.clone(), created_at: *created, archived: *archived, deleted: *deleted });
                }
            }
        }
        Ok(out)
    }
    fn after_change(&self) -> reev_data::Result<()> {
        (self.emit)("broadcast", "onMessage", json!({"channel": "state:task-groups", "payload": {}}));
        Ok(())
    }
}

impl TaskGroupsHost {
    pub fn open(db_path: &Path, workspace_dir: PathBuf) -> Result<Self, ServiceError> {
        let projects = ProjectService::open(db_path, workspace_dir, None)?;
        // Ensure the legacy task tables exist (no-op once the Node host or a previous run migrated them).
        let mut c = Connection::open(db_path)?;
        let has: bool = c.query_row("SELECT count(*) FROM sqlite_master WHERE name='task_groups'", [], |r| r.get::<_, i64>(0))? > 0;
        if !has {
            let bk = db_path.parent().map(|p| p.join("backups")).unwrap_or_else(|| PathBuf::from("backups"));
            reev_data::db::migrate_tasks_index(&mut c, &bk, false).map_err(|e| ServiceError::Db(e.to_string()))?;
        }
        Ok(Self { db_path: db_path.to_path_buf(), projects })
    }
    fn conn(&self) -> Result<Connection, ServiceError> {
        let c = Connection::open(&self.db_path)?;
        c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;")?;
        Ok(c)
    }
    pub fn call(&self, cmd: &str, a: &[Value], emit: &dyn Fn(&str, &str, Value)) -> Result<Value, ServiceError> {
        let conn = self.conn()?;
        let svc = TaskGroupService { db: &conn, host: Hooks { projects: &self.projects, emit } };
        let input = a.first().cloned().unwrap_or(Value::Null);
        match cmd {
            "read" => Ok(serde_json::to_value(svc.read().map_err(de)?)?),
            "save" => {
                let o = input.as_object().ok_or_else(|| ServiceError::Invalid("input must be an object".into()))?;
                strict(o, &["id", "title", "color"])?;
                let id = opt_str(o, "id")?;
                let title = opt_str(o, "title")?;
                let color = opt_str(o, "color")?;
                Ok(serde_json::to_value(svc.save(id.as_deref(), title.as_deref(), color.as_deref()).map_err(de)?)?)
            }
            "ungroup" => {
                svc.ungroup(&nonempty(&input, "id")?).map_err(de)?;
                Ok(Value::Null)
            }
            "move" => {
                let o = input.as_object().ok_or_else(|| ServiceError::Invalid("input must be an object".into()))?;
                strict(o, &["node", "sourceGroupId", "groupId", "anchor"])?;
                let anchor = match o.get("anchor") {
                    None => None,
                    Some(v) => {
                        let ao = v.as_object().ok_or_else(|| ServiceError::Invalid("anchor must be an object".into()))?;
                        strict(ao, &["node", "side"])?;
                        let after = match ao.get("side").and_then(Value::as_str) {
                            Some("before") => false,
                            Some("after") => true,
                            _ => return bad("invalid anchor side"),
                        };
                        Some(Anchor { node: parse_node(ao.get("node").unwrap_or(&Value::Null))?, after })
                    }
                };
                let m = MoveGroupNode { node: parse_node(o.get("node").unwrap_or(&Value::Null))?, source_group_id: nullable_id(o, "sourceGroupId")?, group_id: nullable_id(o, "groupId")?, anchor };
                svc.move_node(&m).map_err(de)?;
                Ok(Value::Null)
            }
            "admit" => {
                let o = input.as_object().ok_or_else(|| ServiceError::Invalid("input must be an object".into()))?;
                strict(o, &["tasks", "placement"])?;
                let tasks = o.get("tasks").and_then(Value::as_array).ok_or_else(|| ServiceError::Invalid("tasks must be an array".into()))?;
                if tasks.len() > 10000 {
                    return bad("too many tasks");
                }
                let tasks = tasks.iter().map(parse_task).collect::<Result<Vec<_>, _>>()?;
                let placement = match o.get("placement") {
                    None => None,
                    Some(v) => {
                        let po = v.as_object().ok_or_else(|| ServiceError::Invalid("placement must be an object".into()))?;
                        strict(po, &["task", "groupId", "creationId"])?;
                        Some(Placement { task: parse_task(po.get("task").unwrap_or(&Value::Null))?, group_id: nullable_id(po, "groupId")?, creation_id: nonempty(po.get("creationId").unwrap_or(&Value::Null), "creationId")? })
                    }
                };
                svc.admit(&tasks, placement.as_ref()).map_err(de)?;
                Ok(Value::Null)
            }
            m => Err(ServiceError::UnknownMethod(format!("task-groups.{m}"))),
        }
    }
}

/// One registration line for the bootstrap: `task-groups` over `{data_dir}/.zcode/v2/tasks-index.sqlite`.
pub fn register_task_groups(r: &mut ServiceRegistry, data_dir: &Path) -> Result<(), ServiceError> {
    let db = reev_services::paths::app_config_dir(data_dir).join("tasks-index.sqlite");
    let host = TaskGroupsHost::open(&db, data_dir.join(".zcode").join("workspace"))?;
    r.register(Arc::new(FnChannel::new("task-groups", COMMANDS, Box::new(move |c, a, e| host.call(c, a, e)))));
    Ok(())
}

/// `cloud-content` channel. The published-asset registry belongs to marketing-touch (desktop-only, dropped),
/// so, exactly like the original with no `publishedAssets`, reads are disabled and every bundle source is refused
/// after the bundle contract (contentBundleSchema) is validated.
pub const CLOUD_CONTENT: &[&str] = &["readPublishedMedia", "prepare", "release"];

fn cloud_content(cmd: &str, a: &[Value]) -> Result<Value, ServiceError> {
    match cmd {
        "readPublishedMedia" => Err(ServiceError::Project("cloud_content_disabled".into())),
        "prepare" => {
            let b = a.first().and_then(|v| v.get("bundle")).and_then(Value::as_object).ok_or_else(|| ServiceError::Invalid("bundle required".into()))?;
            strict(b, &["format", "url", "entry", "sha256", "sizeBytes"])?;
            let sha_ok = b.get("sha256").and_then(Value::as_str).is_some_and(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)));
            let entry_ok = b.get("entry").and_then(Value::as_str).is_some_and(|s| (1..=240).contains(&s.chars().count()));
            let size_ok = match b.get("sizeBytes") { None => true, Some(v) => v.as_i64().is_some_and(|n| n > 0 && n <= 8 * 1024 * 1024) };
            if b.get("format").and_then(Value::as_str) != Some("zip") || b.get("url").and_then(Value::as_str).is_none() || !sha_ok || !entry_ok || !size_ok {
                return bad("invalid bundle");
            }
            Err(ServiceError::Project("cloud_content_source".into()))
        }
        "release" => Ok(Value::Null),
        m => Err(ServiceError::UnknownMethod(format!("cloud-content.{m}"))),
    }
}
pub fn register_cloud_content(r: &mut ServiceRegistry) {
    r.register(Arc::new(FnChannel::new("cloud-content", CLOUD_CONTENT, Box::new(|c, a, _| cloud_content(c, a)))));
}

/// `coding-plan-subscription` channel (billing proxy + client-config snapshot) over the credential store.
pub fn register_coding_plan(r: &mut ServiceRegistry, credentials: Arc<reev_services::credential::CredentialService>, http: Arc<dyn reev_services::oauth_providers::HttpClient>, env: std::collections::HashMap<String, String>) {
    let svc = reev_services::coding_plan::CodingPlanSubscriptionService::new(http, credentials, env);
    r.register(Arc::new(FnChannel::new("coding-plan-subscription", reev_services::coding_plan::COMMANDS, Box::new(move |c, a, _| svc.call(c, a)))));
}

/// `pairing` management channel (device list/revoke/rotate/createCode). Registered for the hub-local caller
/// (`Requester::Local`): with devices already paired, createCode must come through a per-device session instead.
pub fn register_pairing(r: &mut ServiceRegistry, store: reev_services::device_auth::SharedDeviceAuth) {
    r.register(Arc::new(FnChannel::new("pairing", reev_services::device_auth::COMMANDS, Box::new(move |c, a, _| store.call(&reev_services::device_auth::Requester::Local, c, a)))));
}

/// `preview` channel: `mint(path)` -> capability URL on the separate tokenless preview origin (F5).
pub fn register_preview(r: &mut ServiceRegistry, origin: Arc<crate::preview_origin::PreviewOrigin>, opts: crate::http_routes::HttpOptions) {
    r.register(Arc::new(FnChannel::new("preview", &["mint", "revokeAll"], Box::new(move |c, a, _| match c {
        "mint" => {
            let p = a.first().and_then(|v| v.as_str()).unwrap_or("");
            origin.mint(p, &opts).map(|u| serde_json::json!({"url": u})).map_err(|m| reev_services::ServiceError::Project(m.into()))
        }
        "revokeAll" => { origin.revoke_all(); Ok(serde_json::Value::Null) }
        m => Err(reev_services::ServiceError::UnknownMethod(format!("preview.{m}"))),
    }))));
}
