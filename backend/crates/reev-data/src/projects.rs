//! Virtual projects over the legacy tables (project-storage/project-repository.ts + remote-policy.ts).
//! Synchronous SQLite transactions. Errors are `DataError::Rule("project.*")` with the TS messages.
use crate::error::{DataError, Result};
use crate::identity::*;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

/// Pending-handoff bit (1): the task was deleted in this store and the CLI has not yet been told. Set when a task is marked deleted here.
pub const HANDOFF_DELETE: i64 = 1;
/// Pending-handoff bit (2): a user-overridden task title not yet handed to the CLI side.
pub const HANDOFF_TITLE: i64 = 2;
/// Pending-handoff bit (4): reserved for orphan handling. Defined for bit-compatibility; this crate never sets it.
pub const HANDOFF_ORPHAN: i64 = 4;
/// Ownership bit (8): the task's project assignment was decided explicitly (by a move or by creation), so automatic assignment must not override it.
pub const OWNERSHIP_DECIDED: i64 = 8;
/// ZCODE_AGENT_PROVIDER from @zcode/shared.
pub const ZCODE_AGENT_PROVIDER: &str = "zcode";

fn rule<T>(m: &str) -> Result<T> {
    Err(DataError::Rule(m.to_string()))
}

/// A directory attached to a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRoot {
    /// Absolute root path.
    pub root_path: String,
    /// Order among the project's roots, from 0.
    pub position: i64,
    /// True for the primary root.
    pub is_primary: bool,
}
/// A user-visible project grouping tasks by workspace roots, scoped to one host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VirtualProject {
    /// Project id.
    pub id: String,
    /// Owning host id (`local` or a remote host).
    pub host_id: String,
    /// Display name.
    pub name: String,
    /// True when the user renamed the project, so default names no longer apply.
    pub name_overridden: bool,
    /// Sort position; new projects take the smallest position minus one, so they list first.
    pub position: i64,
    /// True when pinned.
    pub pinned: bool,
    /// True when soft-deleted.
    pub deleted: bool,
    /// Creation time, epoch milliseconds.
    pub created_at: i64,
    /// Last update time, epoch milliseconds.
    pub updated_at: i64,
    /// Roots ordered by position.
    pub roots: Vec<ProjectRoot>,
}
/// Identifies a task by workspace and task id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectTaskRef {
    /// Workspace path.
    pub workspace_path: String,
    /// Task id.
    pub task_id: String,
    /// Workspace identity; remote identities encode the host.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_identity: Option<String>,
}
impl ProjectTaskRef {
    /// Reference without a workspace identity.
    pub fn new(path: &str, task_id: &str) -> Self {
        Self { workspace_path: path.into(), task_id: task_id.into(), workspace_identity: None }
    }
    fn key(&self) -> String {
        resolve_workspace_key(&self.workspace_path, self.workspace_identity.as_deref())
    }
}
/// Directories a session may use, resolved from its project and task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDirectories {
    /// Workspace path of the task.
    pub workspace_path: String,
    /// Project the task belongs to, if any.
    pub project_id: Option<String>,
    /// Extra directories granted to the task beyond the project roots.
    pub additional_directories: Vec<String>,
}
/// Tombstone for a deleted task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeletedTask {
    /// Task id.
    pub task_id: String,
    /// Workspace path.
    pub workspace_path: String,
    /// Host id.
    pub host_id: String,
    /// Workspace identity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_identity: Option<String>,
}
/// Result of reading the project tree.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectTree {
    /// Projects owned by the repository's host, ordered by position then id.
    pub projects: Vec<VirtualProject>,
    /// Deleted tasks, present only when requested via `include_deleted_tasks`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_tasks: Option<Vec<DeletedTask>>,
    /// ProjectTask JSON objects (persisted meta spread, then the derived fields).
    pub tasks: Vec<Map<String, Value>>,
}
/// Options for reading the project tree.
#[derive(Debug, Clone, Default)]
pub struct TreeOptions {
    /// Also return soft-deleted projects.
    pub include_deleted: bool,
    /// Also return deleted-task tombstones.
    pub include_deleted_tasks: bool,
    /// None = true.
    pub include_tasks: Option<bool>,
}
/// Input for creating, updating or restoring a project. `None` fields keep the stored value.
#[derive(Debug, Clone, Default)]
pub struct SaveProjectInput {
    /// Existing project id to update; `None` creates a project.
    pub id: Option<String>,
    /// Id of a deleted project to restore (undeletes it and applies the other fields).
    pub restore_project_id: Option<String>,
    /// Host that owns the project; `None` uses the repository's host.
    pub host_id: Option<String>,
    /// New name; sets `name_overridden` when given.
    pub name: Option<String>,
    /// Name to use when no explicit name is given and the stored name is empty.
    pub default_name: Option<String>,
    /// Root paths, in order.
    pub roots: Option<Vec<String>>,
    /// Which root is primary.
    pub primary_root: Option<String>,
    /// Pinned flag.
    pub pinned: Option<bool>,
}
/// Input for the auto-archive and expired-delete sweeps.
#[derive(Debug, Clone)]
pub struct AutoArchiveInput {
    /// Tasks last updated before this time (epoch ms) are archive candidates.
    pub cutoff: i64,
    /// Tasks that are currently running or open. They are never archived or deleted.
    pub active_tasks: Vec<ProjectTaskRef>,
    /// Archived tasks older than this (epoch ms) are deleted; `None` disables deletion.
    pub delete_cutoff: Option<i64>,
}

/// remote-policy.ts
pub fn assert_remote_project_roots(owner: Option<&str>, roots: &[String], previous: Option<&VirtualProject>) -> Result<()> {
    match owner {
        None | Some("local") | Some("") => return Ok(()),
        _ => {}
    }
    if roots.len() != 1 {
        return rule("project.remote-single-root-required");
    }
    if let Some(p) = previous {
        if p.roots.len() != 1 || p.roots[0].root_path != roots[0] {
            return rule("project.remote-root-immutable");
        }
    }
    Ok(())
}
/// Reject task directories that a remote-host project does not allow (no-op for the local host).
pub fn assert_remote_task_directories(owner: Option<&str>, project: Option<&VirtualProject>, workspace_path: &str, additional: &[String]) -> Result<()> {
    match owner {
        None | Some("local") | Some("") => return Ok(()),
        _ => {}
    }
    let Some(project) = project else { return rule("project.remote-project-required") };
    let roots: Vec<String> = project.roots.iter().map(|r| r.root_path.clone()).collect();
    assert_remote_project_roots(owner, &roots, None)?;
    if !additional.is_empty() {
        return rule("project.remote-single-root-required");
    }
    if project.roots.first().map(|r| r.root_path.as_str()) != Some(workspace_path) {
        return rule("project.cwd-not-in-roots");
    }
    Ok(())
}

/// legacy-tasks.ts hostForWorkspace: (hostId, kind).
pub fn host_for_workspace(workspace_key: &str) -> (String, String) {
    let parsed = parse_remote_workspace_identity(workspace_key);
    let kind = match parsed.as_ref().map(|p| p.kind) {
        Some(RemoteKind::Ssh) => "ssh",
        Some(RemoteKind::Wsl) => "wsl",
        Some(RemoteKind::Docker) => "docker",
        Some(RemoteKind::Server) => "server",
        None => "local",
    };
    (remote_host_id_from_workspace_identity(workspace_key).unwrap_or_else(|| "local".into()), kind.to_string())
}

/// legacy-tasks.ts ensureHost.
pub fn ensure_host(db: &Connection, workspace_key: &str, owner: Option<&str>) -> Result<String> {
    let (host_id, kind) = match owner {
        Some(o) if !o.is_empty() => (o.to_string(), if o == "local" { "local".to_string() } else { "server".to_string() }),
        _ => host_for_workspace(workspace_key),
    };
    db.execute("INSERT OR IGNORE INTO hosts(host_id,kind,position) VALUES(?,?,(SELECT count(*) FROM hosts))", params![host_id, kind])?;
    Ok(host_id)
}

fn identity_of(workspace_key: &str, workspace_identity: Option<&str>) -> Option<String> {
    if workspace_identity == Some(workspace_key) {
        Some(workspace_key.to_string())
    } else if is_remote_workspace_identity(workspace_key) {
        Some(workspace_key.to_string())
    } else {
        None
    }
}

fn js_basename(p: &str) -> String {
    let t = p.trim_end_matches('/');
    t.rsplit('/').next().unwrap_or("").to_string()
}

fn parse_exec_dirs(s: &str) -> Result<Vec<String>> {
    let v: Vec<String> = serde_json::from_str(s).map_err(|_| DataError::Rule("execution_directories invalid".into()))?;
    if v.len() > 256 || v.iter().any(|d| d.is_empty()) {
        return rule("execution_directories invalid");
    }
    Ok(v)
}

fn read_projects(db: &Connection, include_deleted: bool) -> Result<Vec<VirtualProject>> {
    let roots: Vec<(String, ProjectRoot)> = db
        .prepare("SELECT project_id,root_path,position,is_primary FROM project_roots ORDER BY position,root_path")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, ProjectRoot { root_path: r.get(1)?, position: r.get(2)?, is_primary: r.get::<_, i64>(3)? == 1 })))?
        .collect::<std::result::Result<_, _>>()?;
    let sql = format!("SELECT project_id,host_id,name,name_overridden,position,pinned,deleted,created_at,updated_at FROM projects {} ORDER BY position,project_id", if include_deleted { "" } else { "WHERE deleted=0" });
    let rows = db
        .prepare(&sql)?
        .query_map([], |r| {
            Ok(VirtualProject {
                id: r.get(0)?,
                host_id: r.get(1)?,
                name: r.get(2)?,
                name_overridden: r.get::<_, i64>(3)? == 1,
                position: r.get(4)?,
                pinned: r.get::<_, i64>(5)? == 1,
                deleted: r.get::<_, i64>(6)? == 1,
                created_at: r.get(7)?,
                updated_at: r.get(8)?,
                roots: vec![],
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows
        .into_iter()
        .map(|mut p| {
            p.roots = roots.iter().filter(|(id, _)| *id == p.id).map(|(_, r)| r.clone()).collect();
            p
        })
        .collect())
}

fn require_project(db: &Connection, id: &str) -> Result<VirtualProject> {
    match read_projects(db, true)?.into_iter().find(|p| p.id == id) {
        Some(p) => Ok(p),
        None => rule("project.not-found"),
    }
}

struct TaskRow {
    host_id: Option<String>,
    root_path: Option<String>,
    project_id: Option<String>,
    execution_directories: Option<String>,
}
fn read_task(db: &Connection, t: &ProjectTaskRef) -> Result<Option<TaskRow>> {
    Ok(db
        .query_row("SELECT host_id,root_path,project_id,execution_directories FROM tasks WHERE workspace_key=? AND task_id=?", params![t.key(), t.task_id], |r| {
            Ok(TaskRow { host_id: r.get(0)?, root_path: r.get(1)?, project_id: r.get(2)?, execution_directories: r.get(3)? })
        })
        .optional()?)
}

fn resolve_directories(db: &Connection, t: &ProjectTaskRef, owner: &str) -> Result<ProjectDirectories> {
    let row = read_task(db, t)?;
    if let Some(r) = &row {
        if r.host_id.as_deref() != Some(owner) {
            return rule("project.host-mismatch");
        }
    }
    let workspace_path = row.as_ref().and_then(|r| r.root_path.clone()).unwrap_or_else(|| t.workspace_path.clone());
    let project = match row.as_ref().and_then(|r| r.project_id.as_deref()) {
        Some(id) => Some(require_project(db, id)?),
        None => None,
    };
    if let Some(p) = &project {
        if row.as_ref().and_then(|r| r.host_id.as_deref()) != Some(p.host_id.as_str()) {
            return rule("project.host-mismatch");
        }
    }
    let exec = match row.as_ref().and_then(|r| r.execution_directories.as_deref()) {
        Some(s) => Some(parse_exec_dirs(s)?),
        None => None,
    };
    assert_remote_task_directories(Some(owner), project.as_ref(), &workspace_path, exec.as_deref().unwrap_or(&[]))?;
    let additional = match exec {
        Some(e) => e,
        None => project.as_ref().map(|p| p.roots.iter().map(|r| r.root_path.clone()).filter(|p| *p != workspace_path).collect()).unwrap_or_default(),
    };
    Ok(ProjectDirectories { workspace_path, project_id: project.map(|p| p.id), additional_directories: additional })
}

fn read_tasks(db: &Connection) -> Result<Vec<Map<String, Value>>> {
    struct R {
        task_id: String,
        root_path: Option<String>,
        workspace_identity: Option<String>,
        workspace_key: String,
        title: String,
        cli_title: Option<String>,
        title_overridden: i64,
        cli_title_source: Option<String>,
        cli_created_at: i64,
        cli_updated_at: Option<i64>,
        cli_last_outcome: Option<String>,
        meta_json: Option<String>,
        pinned: i64,
        archived: i64,
        unread_at: Option<i64>,
        project_id: Option<String>,
        host_id: Option<String>,
    }
    let rows = db
        .prepare("SELECT task_id,root_path,workspace_identity,workspace_key,title,cli_title,title_overridden,cli_title_source,cli_created_at,cli_updated_at,cli_last_outcome,meta_json,pinned,archived,unread_at,project_id,host_id FROM tasks WHERE provider=? AND deleted=0 AND coalesce(cli_deleted,0)=0 AND cli_created_at IS NOT NULL ORDER BY cli_updated_at DESC,task_id")?
        .query_map([ZCODE_AGENT_PROVIDER], |r| {
            Ok(R {
                task_id: r.get(0)?,
                root_path: r.get(1)?,
                workspace_identity: r.get(2)?,
                workspace_key: r.get(3)?,
                title: r.get(4)?,
                cli_title: r.get(5)?,
                title_overridden: r.get(6)?,
                cli_title_source: r.get(7)?,
                cli_created_at: r.get(8)?,
                cli_updated_at: r.get(9)?,
                cli_last_outcome: r.get(10)?,
                meta_json: r.get(11)?,
                pinned: r.get(12)?,
                archived: r.get(13)?,
                unread_at: r.get(14)?,
                project_id: r.get(15)?,
                host_id: r.get(16)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut out = vec![];
    for r in rows {
        let mut m: Map<String, Value> = match r.meta_json.as_deref() {
            Some(s) => match serde_json::from_str::<Value>(s)? {
                Value::Object(o) => o,
                _ => Map::new(),
            },
            None => Map::new(),
        };
        let trace = m.get("traceId").filter(|v| !v.is_null()).cloned().unwrap_or_else(|| json!(uuid::Uuid::new_v4().to_string()));
        let mode = m.get("mode").filter(|v| !v.is_null()).cloned().unwrap_or_else(|| json!("default"));
        m.insert("taskId".into(), json!(r.task_id));
        m.insert("traceId".into(), trace);
        m.insert("workspacePath".into(), json!(r.root_path.clone().unwrap_or_default()));
        match identity_of(&r.workspace_key, r.workspace_identity.as_deref()) {
            Some(i) => m.insert("workspaceIdentity".into(), json!(i)),
            None => m.remove("workspaceIdentity"),
        };
        let title = if r.title_overridden == 1 { r.title.clone() } else { r.cli_title.clone().unwrap_or_default() };
        m.insert("title".into(), json!(title));
        m.insert("titleOverridden".into(), json!(r.title_overridden == 1 || r.cli_title_source.as_deref() == Some("custom")));
        m.insert("createdAt".into(), json!(r.cli_created_at));
        m.insert("updatedAt".into(), json!(r.cli_updated_at.unwrap_or(0)));
        match r.cli_last_outcome.as_deref() {
            Some("error") => m.insert("status".into(), json!("error")),
            Some(o) if !o.is_empty() => m.insert("status".into(), json!("completed")),
            _ => m.remove("status"),
        };
        m.insert("mode".into(), mode);
        m.insert("pinned".into(), json!(r.pinned == 1));
        m.insert("archived".into(), json!(r.archived == 1));
        match r.unread_at {
            Some(u) => m.insert("unreadAt".into(), json!(u)),
            None => m.remove("unreadAt"),
        };
        m.insert("projectId".into(), json!(r.project_id));
        m.insert("hostId".into(), json!(r.host_id.unwrap_or_default()));
        out.push(m);
    }
    Ok(out)
}

/// Synchronous repository over the project tables, scoped to one owner host.
pub struct ProjectRepository<'c> {
    db: &'c Connection,
    owner_host_id: Option<String>,
    now: Box<dyn Fn() -> i64 + 'c>,
    new_id: Box<dyn Fn() -> String + 'c>,
}

/// Current wall clock in epoch milliseconds (0 if the clock is before the epoch).
pub fn wall_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

impl<'c> ProjectRepository<'c> {
    /// Repository for `db`, scoped to `owner_host_id` (`None` means `local`). Uses the wall clock and random UUIDs.
    pub fn new(db: &'c Connection, owner_host_id: Option<&str>) -> Self {
        Self { db, owner_host_id: owner_host_id.map(String::from), now: Box::new(wall_ms), new_id: Box::new(|| uuid::Uuid::new_v4().to_string()) }
    }
    /// Replace the clock (epoch ms), for deterministic tests.
    pub fn with_clock(mut self, f: impl Fn() -> i64 + 'c) -> Self {
        self.now = Box::new(f);
        self
    }
    fn owner(&self) -> &str {
        self.owner_host_id.as_deref().unwrap_or("local")
    }
    fn owner_opt(&self) -> Option<&str> {
        self.owner_host_id.as_deref()
    }

    fn transaction<T>(&self, write: bool, run: impl FnOnce() -> Result<T>) -> Result<T> {
        self.db.execute_batch(if write { "BEGIN IMMEDIATE" } else { "BEGIN" })?;
        match run() {
            Ok(v) => {
                self.db.execute_batch("COMMIT")?;
                Ok(v)
            }
            Err(e) => {
                if !self.db.is_autocommit() {
                    let _ = self.db.execute_batch("ROLLBACK");
                }
                Err(e)
            }
        }
    }

    fn task_ref_from(workspace_path: Option<String>, workspace_key: String, workspace_identity: Option<String>, task_id: String) -> ProjectTaskRef {
        ProjectTaskRef { workspace_path: workspace_path.unwrap_or_default(), task_id, workspace_identity: identity_of(&workspace_key, workspace_identity.as_deref()) }
    }

    /// Archive tasks of this host that are not pinned, archived or deleted, not in `active_tasks`, and last updated before `cutoff`. Returns the archived tasks.
    pub fn archive_inactive(&self, input: &AutoArchiveInput) -> Result<Vec<ProjectTaskRef>> {
        self.transaction(true, || {
            let active: std::collections::HashSet<(String, String)> = input.active_tasks.iter().map(|t| (t.key(), t.task_id.clone())).collect();
            let cands = self
                .db
                .prepare("SELECT workspace_key,workspace_path,workspace_identity,task_id FROM tasks WHERE archived=0 AND pinned=0 AND deleted=0 AND coalesce(cli_deleted,0)=0 AND cli_updated_at < ? AND host_id=?")?
                .query_map(params![input.cutoff, self.owner()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, String>(3)?)))?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            let mut out = vec![];
            for (key, path, ident, id) in cands {
                if active.contains(&(key.clone(), id.clone())) {
                    continue;
                }
                self.db.execute("UPDATE tasks SET archived=1, archived_at=? WHERE workspace_key=? AND task_id=?", params![(self.now)(), key, id])?;
                out.push(Self::task_ref_from(path, key, ident, id));
            }
            Ok(out)
        })
    }

    /// Mark as deleted the archived, unpinned tasks of this host whose archive time (or last update) is before `delete_cutoff`, skipping `active_tasks`. Sets the delete handoff bit. Returns the deleted tasks; empty when no cutoff is given.
    pub fn delete_expired_archived(&self, input: &AutoArchiveInput) -> Result<Vec<ProjectTaskRef>> {
        let Some(delete_cutoff) = input.delete_cutoff else { return Ok(vec![]) };
        self.transaction(true, || {
            let active: std::collections::HashSet<(String, String)> = input.active_tasks.iter().map(|t| (t.key(), t.task_id.clone())).collect();
            let cands = self
                .db
                .prepare("SELECT workspace_key,workspace_path,workspace_identity,task_id FROM tasks WHERE host_id=? AND archived=1 AND pinned=0 AND deleted=0 AND coalesce(cli_deleted,0)=0 AND cli_created_at IS NOT NULL AND coalesce(archived_at, cli_updated_at) < ?")?
                .query_map(params![self.owner(), delete_cutoff], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, String>(3)?)))?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            let mut out = vec![];
            for (key, path, ident, id) in cands {
                if active.contains(&(key.clone(), id.clone())) {
                    continue;
                }
                self.db.execute("UPDATE tasks SET deleted=1, handoff_pending=handoff_pending|1 WHERE workspace_key=? AND task_id=?", params![key, id])?;
                out.push(Self::task_ref_from(path, key, ident, id));
            }
            Ok(out)
        })
    }

    /// Read projects and, unless `include_tasks` is false, the task list, in one read transaction.
    pub fn read_tree(&self, o: &TreeOptions) -> Result<ProjectTree> {
        let read = || -> Result<ProjectTree> {
            let projects = read_projects(self.db, o.include_deleted)?.into_iter().filter(|p| p.host_id == self.owner()).collect();
            let deleted_tasks = if o.include_deleted_tasks {
                Some(
                    self.db
                        .prepare("SELECT task_id,workspace_path,workspace_identity,host_id FROM tasks WHERE host_id=? AND (deleted=1 OR coalesce(cli_deleted,0)=1)")?
                        .query_map([self.owner()], |r| {
                            Ok(DeletedTask { task_id: r.get(0)?, workspace_path: r.get::<_, Option<String>>(1)?.unwrap_or_default(), workspace_identity: r.get(2)?, host_id: r.get(3)? })
                        })?
                        .collect::<std::result::Result<Vec<_>, _>>()?,
                )
            } else {
                None
            };
            let tasks = if o.include_tasks == Some(false) {
                vec![]
            } else {
                read_tasks(self.db)?.into_iter().filter(|t| t.get("hostId").and_then(|v| v.as_str()) == Some(self.owner())).collect()
            };
            Ok(ProjectTree { projects, deleted_tasks, tasks })
        };
        if !self.db.is_autocommit() {
            read()
        } else {
            self.transaction(false, read)
        }
    }

    /// Create, update or restore a project in one transaction. Enforces the remote-host root policy.
    pub fn save_project(&self, input: &SaveProjectInput) -> Result<VirtualProject> {
        self.transaction(true, || {
            let lookup = input.id.as_ref().or(input.restore_project_id.as_ref());
            let old = match lookup {
                Some(id) => Some(require_project(self.db, id)?),
                None => None,
            };
            if input.id.is_some() && old.as_ref().is_some_and(|o| o.deleted) {
                return rule("project.deleted");
            }
            let host_id = self.owner().to_string();
            if old.as_ref().is_some_and(|o| o.host_id != host_id) {
                return rule("project.cross-host-move");
            }
            if input.host_id.as_ref().is_some_and(|h| *h != host_id) {
                return rule("project.host-immutable");
            }
            let mut roots: Vec<String> = vec![];
            let src: Vec<String> = match (&input.roots, &old) {
                (Some(r), _) => r.clone(),
                (None, Some(o)) => o.roots.iter().map(|r| r.root_path.clone()).collect(),
                _ => vec![],
            };
            for r in src {
                if !roots.contains(&r) {
                    roots.push(r);
                }
            }
            assert_remote_project_roots(self.owner_opt(), &roots, old.as_ref())?;
            if input.restore_project_id.is_some() {
                let ok = old.as_ref().is_some_and(|o| o.deleted && roots.len() == o.roots.len() && roots.iter().all(|r| o.roots.iter().any(|e| e.root_path == *r)));
                if !ok {
                    return rule("project.restore-roots-mismatch");
                }
            }
            let primary: Option<String> = input.primary_root.clone().or_else(|| old.as_ref().and_then(|o| o.roots.iter().find(|r| r.is_primary && roots.contains(&r.root_path)).map(|r| r.root_path.clone()))).or_else(|| roots.first().cloned());
            if let Some(p) = &primary {
                if !roots.contains(p) {
                    return rule("project.invalid-primary-root");
                }
            }
            let id = old.as_ref().map(|o| o.id.clone()).unwrap_or_else(|| (self.new_id)());
            let overridden = match &input.name {
                Some(n) => !js_trim(n).is_empty(),
                None => old.as_ref().map(|o| o.name_overridden).unwrap_or(false),
            };
            let base_name = input
                .name
                .as_deref()
                .map(js_trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .or_else(|| if overridden { old.as_ref().map(|o| o.name.clone()).filter(|s| !s.is_empty()) } else { None })
                .or_else(|| roots.first().map(|r| js_basename(r)).filter(|s| !s.is_empty()))
                .or_else(|| input.default_name.as_deref().map(js_trim).filter(|s| !s.is_empty()).map(String::from))
                .or_else(|| old.as_ref().map(|o| o.name.clone()).filter(|s| !s.is_empty()))
                .unwrap_or_else(|| "New project".into());
            let mut name = base_name.clone();
            let mut suffix = 2;
            while self.db.query_row("SELECT 1 FROM projects WHERE host_id=? AND name=? AND deleted=0 AND project_id<>?", params![host_id, name, id], |_| Ok(())).optional()?.is_some() {
                name = format!("{base_name} ({suffix})");
                suffix += 1;
            }
            let now = (self.now)();
            let pinned = input.pinned.or(old.as_ref().map(|o| o.pinned)).unwrap_or(false);
            self.db.execute(
                "INSERT INTO projects(project_id,host_id,name,name_overridden,position,pinned,pinned_at,created_at,updated_at) VALUES(?,?,?,?,(SELECT coalesce(min(position),1)-1 FROM projects WHERE host_id=?),?,?,?,?) ON CONFLICT(project_id) DO UPDATE SET name=excluded.name,name_overridden=excluded.name_overridden,pinned=excluded.pinned,pinned_at=excluded.pinned_at,deleted=0,deleted_at=NULL,updated_at=excluded.updated_at",
                params![id, host_id, name, overridden as i64, host_id, pinned as i64, if pinned { Some(now) } else { None }, now, now],
            )?;
            self.db.execute("DELETE FROM project_roots WHERE project_id=?", [&id])?;
            for (pos, root) in roots.iter().enumerate() {
                self.db.execute("INSERT INTO project_roots(project_id,root_path,position,is_primary) VALUES(?,?,?,?)", params![id, root, pos as i64, (Some(root) == primary.as_ref()) as i64])?;
            }
            require_project(self.db, &id)
        })
    }

    /// Give a project without roots its first (primary) root. A project that already has roots is left unchanged. Rejects deleted or cross-host projects.
    pub fn initialize_project_root(&self, id: &str, path: &str) -> Result<VirtualProject> {
        self.transaction(true, || {
            let p = require_project(self.db, id)?;
            if p.host_id != self.owner() {
                return rule("project.cross-host-move");
            }
            if p.deleted {
                return rule("project.deleted");
            }
            assert_remote_project_roots(self.owner_opt(), &[path.to_string()], Some(&p))?;
            if p.roots.is_empty() {
                self.db.execute("INSERT INTO project_roots(project_id,root_path,position,is_primary) VALUES(?,?,0,1)", params![id, path])?;
                self.db.execute("UPDATE projects SET updated_at=? WHERE project_id=?", params![(self.now)(), id])?;
            }
            require_project(self.db, id)
        })
    }

    /// Soft-delete a project of this host. No-op if already deleted or owned by another host.
    pub fn delete_project(&self, id: &str) -> Result<()> {
        let now = (self.now)();
        self.db.execute("UPDATE projects SET deleted=1,deleted_at=?,updated_at=? WHERE project_id=? AND deleted=0 AND host_id=?", params![now, now, id, self.owner()])?;
        Ok(())
    }

    /// Assign a task to a project and mark ownership decided. The task's root must already be a project root unless `add_missing_root` is true, in which case it is appended.
    pub fn move_task(&self, task: &ProjectTaskRef, project_id: &str, add_missing_root: bool) -> Result<()> {
        self.transaction(true, || {
            let project = require_project(self.db, project_id)?;
            if project.deleted {
                return rule("project.deleted");
            }
            let Some(row) = read_task(self.db, task)? else { return rule("project.task-not-found") };
            if project.host_id != self.owner() || row.host_id.as_deref() != Some(project.host_id.as_str()) {
                return rule("project.cross-host-move");
            }
            let root_path = row.root_path.clone().unwrap_or_default();
            assert_remote_task_directories(self.owner_opt(), Some(&project), &root_path, &[])?;
            if !project.roots.iter().any(|r| r.root_path == root_path) {
                if !add_missing_root {
                    return rule("project.root-confirmation-required");
                }
                self.db.execute("INSERT INTO project_roots(project_id,root_path,position,is_primary) VALUES(?,?,?,?)", params![project.id, root_path, project.roots.len() as i64, project.roots.is_empty() as i64])?;
            }
            self.db.execute("UPDATE tasks SET project_id=?,handoff_pending=handoff_pending | ? WHERE workspace_key=? AND task_id=?", params![project.id, OWNERSHIP_DECIDED, task.key(), task.task_id])?;
            Ok(())
        })
    }

    /// Set project positions to the order of `ids`. Rejects duplicates and projects of other hosts.
    pub fn reorder_projects(&self, ids: &[String]) -> Result<()> {
        self.transaction(true, || {
            let set: std::collections::HashSet<&String> = ids.iter().collect();
            if set.len() != ids.len() {
                return rule("project.duplicate-order");
            }
            for (pos, id) in ids.iter().enumerate() {
                if require_project(self.db, id)?.host_id != self.owner() {
                    return rule("project.cross-host-move");
                }
                self.db.execute("UPDATE projects SET position=? WHERE project_id=?", params![pos as i64, id])?;
            }
            Ok(())
        })
    }

    /// Resolve the directories a session may use for `task`.
    pub fn resolve_session_directories(&self, task: &ProjectTaskRef) -> Result<ProjectDirectories> {
        self.transaction(false, || resolve_directories(self.db, task, self.owner()))
    }

    /// Record a task created by the controller before the CLI knows it, with ownership decided. A task that already exists is left unchanged; otherwise returns the resolved directories.
    pub fn reserve_created_task(&self, task: &ProjectTaskRef, project_id: Option<&str>, additional_directories: Option<&[String]>) -> Result<ProjectDirectories> {
        self.transaction(true, || {
            let key = task.key();
            let host = ensure_host(self.db, &key, self.owner_opt())?;
            if host != self.owner() {
                return rule("project.cross-host-move");
            }
            if read_task(self.db, task)?.is_none() {
                let proj = match project_id {
                    Some(id) => Some(require_project(self.db, id)?),
                    None => None,
                };
                assert_remote_task_directories(self.owner_opt(), proj.as_ref(), &task.workspace_path, additional_directories.unwrap_or(&[]))?;
                if let Some(p) = &proj {
                    if p.deleted && additional_directories.is_none() {
                        return rule("project.deleted");
                    }
                    if p.host_id != host {
                        return rule("project.cross-host-move");
                    }
                    if additional_directories.is_none() && !p.roots.iter().any(|r| r.root_path == task.workspace_path) {
                        return rule("project.cwd-not-in-roots");
                    }
                }
                let mut meta = json!({
                    "taskId": task.task_id,
                    "traceId": format!("zcode-{}", task.task_id),
                    "title": "",
                    "workspacePath": task.workspace_path,
                });
                if let Some(i) = &task.workspace_identity {
                    if !i.is_empty() {
                        meta["workspaceIdentity"] = json!(i);
                    }
                }
                meta["createdAt"] = json!(0);
                meta["updatedAt"] = json!(0);
                meta["mode"] = json!("default");
                let exec = match additional_directories {
                    Some(d) => Some(serde_json::to_string(&parse_exec_dirs(&serde_json::to_string(d)?)?)?),
                    None => None,
                };
                self.db.execute(
                    "INSERT INTO tasks(workspace_key,workspace_path,workspace_identity,task_id,created_at,updated_at,host_id,root_path,project_id,handoff_pending,execution_directories,meta_json) VALUES(?,?,?,?,0,0,?,?,?,?,?,?)",
                    params![key, task.workspace_path, task.workspace_identity, task.task_id, host, task.workspace_path, project_id, OWNERSHIP_DECIDED, exec, serde_json::to_string(&meta)?],
                )?;
            }
            resolve_directories(self.db, task, self.owner())
        })
    }
}
