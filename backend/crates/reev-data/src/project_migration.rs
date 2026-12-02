//! Project-storage data steps that the S0 port skipped: `migrateProjects` (0005 seed from legacy settings),
//! `migrateDefaultWorkspaceTasks` (0006), `migrateInitialWorkspaceOrder` (0007), and the per-startup
//! `reconcileLegacy` / `admitTaskIdentity` (legacy-tasks.ts). Context is passed through a thread-local
//! because migration apply hooks are plain `fn` pointers.
use crate::error::Result;
use crate::identity::*;
use crate::projects::{ensure_host, host_for_workspace, wall_ms, HANDOFF_DELETE, HANDOFF_TITLE, OWNERSHIP_DECIDED};
use crate::schema::has_table;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// ProjectMigrationContext (settings are the legacy AppSettings subset, as raw JSON).
#[derive(Default)]
pub struct ProjectMigrationContext {
    /// Host id for migrated rows; `None` means `local`.
    pub host_id: Option<String>,
    /// Clock in epoch milliseconds; `None` uses the wall clock.
    pub now: Option<Box<dyn Fn() -> i64>>,
    /// Legacy `lastWorkspaceSession` entries as raw JSON.
    pub last_workspace_session: Vec<Value>,
    /// Legacy connection profiles as raw JSON. Retired profiles are skipped.
    pub connection_profiles: Vec<Value>,
    /// Legacy source servers as raw JSON.
    pub source_servers: Vec<Value>,
    /// Warnings collected during migration, for the caller to show.
    pub warnings: RefCell<Vec<String>>,
}
impl ProjectMigrationContext {
    fn now(&self) -> i64 {
        self.now.as_ref().map(|f| f()).unwrap_or_else(wall_ms)
    }
    fn host(&self) -> &str {
        self.host_id.as_deref().unwrap_or("local")
    }
}

thread_local! {
    static CTX: RefCell<Option<Rc<ProjectMigrationContext>>> = const { RefCell::new(None) };
    static FIRST_PROJECT_MIGRATION: Cell<bool> = const { Cell::new(false) };
}
/// With context.
pub fn with_context<T>(ctx: Rc<ProjectMigrationContext>, f: impl FnOnce() -> T) -> T {
    let prev = CTX.with(|c| c.replace(Some(ctx)));
    FIRST_PROJECT_MIGRATION.with(|c| c.set(false));
    let r = f();
    CTX.with(|c| *c.borrow_mut() = prev);
    r
}
fn ctx() -> Rc<ProjectMigrationContext> {
    CTX.with(|c| c.borrow().clone()).unwrap_or_default()
}

// ---- identity builders (remote-workspace-identity.ts) ----
fn normalize_path_for_identity(p: &str) -> String {
    let mut s = p.replace('\\', "/");
    while s.contains("//") {
        s = s.replace("//", "/");
    }
    format!("/{}", s.trim_matches('/'))
}
fn normalize_server_id(id: &str) -> Option<String> {
    let lower = js_trim(id).to_lowercase();
    let mut out = String::new();
    let mut in_bad = false;
    for ch in lower.chars() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '.' || ch == '_' || ch == '-' {
            out.push(ch);
            in_bad = false;
        } else if !in_bad {
            out.push('-');
            in_bad = true;
        }
    }
    let t = out.trim_matches('-').to_string();
    (!t.is_empty()).then_some(t)
}
/// Build server remote workspace identity.
pub fn build_server_remote_workspace_identity(server_id: &str, path: &str) -> Option<String> {
    Some(format!("remote:server:{}:{}", normalize_server_id(server_id)?, normalize_path_for_identity(path)))
}
fn url_host(url: &str) -> Option<String> {
    let t = js_trim(url);
    let (scheme, rest) = t.split_once("://")?;
    if scheme.is_empty() || !scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) {
        return None;
    }
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let auth = auth.rsplit('@').next().unwrap_or("").to_lowercase();
    if auth.is_empty() {
        return None;
    }
    let default = match scheme.to_lowercase().as_str() {
        "http" | "ws" => Some(":80"),
        "https" | "wss" => Some(":443"),
        _ => None,
    };
    Some(match default {
        Some(d) if auth.ends_with(d) => auth[..auth.len() - d.len()].to_string(),
        _ => auth,
    })
}
fn s(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(|x| x.as_str()).map(String::from)
}
/// buildRemoteWorkspaceIdentity(path, target). None only when a server id has no identity-safe character.
pub fn build_remote_workspace_identity(path: &str, target: &Value) -> Option<String> {
    let np = normalize_path_for_identity(path);
    match s(target, "kind")?.as_str() {
        "ssh" => {
            let port = target.get("port").filter(|p| !p.is_null()).map(|p| p.to_string()).unwrap_or_else(|| "22".into());
            Some(format!("remote:ssh:{}:{}:{}:{}", js_trim(&s(target, "host")?).to_lowercase(), port, js_trim(&s(target, "username")?), np))
        }
        "wsl" => {
            let distro = s(target, "distro").map(|d| js_trim(&d).to_string()).filter(|d| !d.is_empty()).unwrap_or_else(|| "default".into());
            match s(target, "user").map(|u| js_trim(&u).to_string()).filter(|u| !u.is_empty()) {
                Some(u) => Some(format!("remote:wsl:{distro}:{u}:{np}")),
                None => Some(format!("remote:wsl:{distro}:{np}")),
            }
        }
        "docker" => Some(format!("remote:docker:{}:{}", s(target, "container")?, np)),
        "server" => {
            let explicit = s(target, "serverId").map(|x| js_trim(&x).to_string()).filter(|x| !x.is_empty()).or_else(|| s(target, "name").map(|x| js_trim(&x).to_string()).filter(|x| !x.is_empty()));
            let url = s(target, "url").unwrap_or_default();
            let id = explicit.unwrap_or_else(|| url_host(&url).unwrap_or_else(|| js_trim(&url).to_string()));
            build_server_remote_workspace_identity(&id, &np)
        }
        _ => None,
    }
}

fn root_name(path: &str) -> String {
    let win = path.contains('\\');
    let t = if win { path.trim_end_matches(['\\', '/']) } else { path.trim_end_matches('/') };
    let last = if win { t.rsplit(['\\', '/']).next().unwrap_or("") } else { t.rsplit('/').next().unwrap_or("") };
    let last = if win && last.len() == 2 && last.ends_with(':') { "" } else { last };
    if last.is_empty() { path.to_string() } else { last.to_string() }
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// legacy-tasks.ts uniqueRootProject
pub fn unique_root_project(db: &Connection, host_id: &str, root_path: &str) -> Result<Option<String>> {
    let ids: Vec<String> = db
        .prepare("SELECT p.project_id FROM projects p JOIN project_roots r USING(project_id) WHERE p.host_id=? AND p.deleted=0 AND r.root_path=? LIMIT 2")?
        .query_map(params![host_id, root_path], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    Ok(if ids.len() == 1 { ids.into_iter().next() } else { None })
}

fn create_project(db: &Connection, host_id: &str, name: &str, roots: &[String], overridden: bool, now: i64) -> Result<String> {
    let mut unique = if name.is_empty() { "新项目".to_string() } else { name.to_string() };
    let mut suffix = 2;
    while db.query_row("SELECT 1 FROM projects WHERE host_id=? AND name=? AND deleted=0", params![host_id, unique], |_| Ok(())).optional()?.is_some() {
        unique = format!("{name} ({suffix})");
        suffix += 1;
    }
    let id = new_id();
    db.execute("INSERT INTO projects(project_id,host_id,name,name_overridden,position,created_at,updated_at) VALUES(?,?,?,?,(SELECT count(*) FROM projects WHERE host_id=?),?,?)", params![id, host_id, unique, overridden as i64, host_id, now, now])?;
    for (i, r) in roots.iter().enumerate() {
        db.execute("INSERT INTO project_roots(project_id,root_path,position,is_primary) VALUES(?,?,?,?)", params![id, r, i as i64, (i == 0) as i64])?;
    }
    Ok(id)
}

fn migrate_connection_hosts(db: &Connection, c: &ProjectMigrationContext) -> Result<Vec<(String, String)>> {
    let mut aliases: Vec<(String, String)> = vec![];
    let set = |a: &mut Vec<(String, String)>, k: String, v: String| {
        if let Some(e) = a.iter_mut().find(|(x, _)| *x == k) {
            e.1 = v;
        } else {
            a.push((k, v));
        }
    };
    let preferred: Vec<String> = c.source_servers.iter().filter_map(|x| s(x, "preferredProfileId")).collect();
    let mut profiles: Vec<&Value> = c.connection_profiles.iter().filter(|p| s(p, "lifecycleState").as_deref() != Some("retired")).collect();
    let is_pref = |p: &Value| s(p, "profileId").is_some_and(|id| preferred.contains(&id));
    profiles.sort_by_key(|p| std::cmp::Reverse(is_pref(p)));
    let mut written: Vec<String> = vec![];
    for p in profiles {
        let Some(target) = p.get("target") else { continue };
        let Some(address_identity) = build_remote_workspace_identity("/", target) else { continue };
        let address_id = host_for_workspace(&address_identity).0;
        let stable_id = match s(p, "sourceServerId").filter(|x| !x.is_empty()) {
            Some(sid) => match build_server_remote_workspace_identity(&sid, "/") {
                Some(i) => host_for_workspace(&i).0,
                None => continue,
            },
            None => address_id.clone(),
        };
        set(&mut aliases, address_id, stable_id.clone());
        set(&mut aliases, stable_id.clone(), stable_id.clone());
        if written.contains(&stable_id) {
            continue;
        }
        written.push(stable_id.clone());
        ensure_host(db, &address_identity, Some(&stable_id))?;
        db.execute("UPDATE hosts SET kind=?,target_json=?,membership_id=?,last_opened_at=? WHERE host_id=?", params![s(target, "kind"), serde_json::to_string(target)?, new_id(), p.get("lastConnectedAt").and_then(|x| x.as_i64()), stable_id])?;
    }
    Ok(aliases)
}

/// migrateProjects (0005 data steps; the schema part is the frozen reconcile in defs.rs).
pub fn migrate_projects(db: &Connection) -> Result<()> {
    let c = ctx();
    let now = c.now();
    ensure_host(db, "local", c.host_id.as_deref())?;
    initialize_legacy_task_identity(db, false, c.host_id.as_deref())?;
    let remote_owner = c.host() != "local";
    let aliases = if remote_owner { vec![] } else { migrate_connection_hosts(db, &c)? };
    let mut workspaces: Vec<(String, String, String)> = vec![]; // (key, path, host)
    let put = |w: &mut Vec<(String, String, String)>, path: &str, host: &str| {
        if let Some(e) = w.iter_mut().find(|x| x.0 == path) {
            e.1 = path.into();
            e.2 = host.into();
        } else {
            w.push((path.into(), path.into(), host.into()));
        }
    };
    for entry in &c.last_workspace_session {
        let kind = s(entry, "kind");
        let path = s(entry, "workspacePath").unwrap_or_default();
        if kind.as_deref() == Some("local") && s(entry, "workspacePurpose").as_deref() != Some("conversation") {
            put(&mut workspaces, &path, c.host());
        }
        if kind.as_deref() != Some("remote") || c.host() != "local" {
            continue;
        }
        let target = entry.get("target").cloned().unwrap_or(Value::Null);
        let Some(identity) = s(entry, "workspaceIdentity").or_else(|| build_remote_workspace_identity(&path, &target)) else { continue };
        let known = aliases.iter().find(|(k, _)| *k == host_for_workspace(&identity).0).map(|(_, v)| v.clone());
        let host_id = ensure_host(db, &identity, known.as_deref())?;
        db.execute(
            "UPDATE hosts SET target_json=coalesce(target_json,?),last_connection_status=?,last_connection_error=?,last_opened_at=? WHERE host_id=?",
            params![serde_json::to_string(&target)?, s(entry, "lastConnectionStatus"), s(entry, "lastConnectionError"), entry.get("lastOpenedAt").and_then(|x| x.as_i64()), host_id],
        )?;
        db.execute(
            "INSERT INTO remote_project_entries(entry_id,host_id,cached_name,cached_roots_json,legacy_workspace_json) VALUES(?,?,?,?,?)",
            params![new_id(), host_id, root_name(&path), serde_json::to_string(&json!([{"rootPath": path, "position": 0, "isPrimary": true}]))?, serde_json::to_string(entry)?],
        )?;
    }
    if remote_owner && has_table(db, "tasks")? {
        let conversations: Vec<String> = c.last_workspace_session.iter().filter(|e| s(e, "workspacePurpose").as_deref() == Some("conversation")).filter_map(|e| s(e, "workspacePath")).collect();
        let rows: Vec<String> = db
            .prepare("SELECT root_path FROM tasks WHERE host_id=? AND project_id IS NULL AND deleted=0 AND replace(root_path, char(92), '/') NOT GLOB '*/.zcode/workspace/*' GROUP BY root_path ORDER BY max(updated_at) DESC, root_path")?
            .query_map([c.host()], |r| r.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        for rp in rows {
            if !workspaces.iter().any(|w| w.0 == rp) && !conversations.contains(&rp) {
                put(&mut workspaces, &rp, c.host());
            }
        }
    }
    let hosts: Vec<String> = db.prepare("SELECT host_id FROM hosts WHERE target_json IS NOT NULL AND membership_id IS NULL")?.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
    for h in hosts {
        db.execute("UPDATE hosts SET membership_id=? WHERE host_id=?", params![new_id(), h])?;
    }
    let tasks = has_table(db, "tasks")?;
    for (key, path, host) in &workspaces {
        let pid = create_project(db, host, &root_name(path), std::slice::from_ref(path), false, now)?;
        if tasks {
            db.execute("UPDATE tasks SET project_id=? WHERE workspace_key=?", params![pid, key])?;
        }
    }
    if tasks {
        let rows: Vec<(String, String, String, String)> = db
            .prepare("SELECT workspace_key,task_id,host_id,root_path FROM tasks WHERE project_id IS NULL")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, Option<String>>(2)?.unwrap_or_default(), r.get::<_, Option<String>>(3)?.unwrap_or_default())))?
            .collect::<std::result::Result<_, _>>()?;
        for (wk, tid, host, root) in rows {
            let p = unique_root_project(db, &host, &root)?;
            db.execute("UPDATE tasks SET project_id=? WHERE workspace_key=? AND task_id=?", params![p, wk, tid])?;
        }
        db.execute_batch(&format!("UPDATE tasks SET handoff_pending=handoff_pending | {OWNERSHIP_DECIDED}"))?;
        let dup: Option<(String, String, i64)> = db.query_row("SELECT host_id,task_id,count(*) AS count FROM tasks GROUP BY host_id,task_id HAVING count(*)>1 LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
        db.execute_batch(&format!("CREATE {}INDEX IF NOT EXISTS idx_tasks_host_task ON tasks(host_id,task_id)", if dup.is_some() { "" } else { "UNIQUE " }))?;
        if let Some((h, t, n)) = dup {
            c.warnings.borrow_mut().push(format!("历史 task ID 存在冲突，host/task 索引暂用非唯一索引: {h}/{t}/{n}"));
        }
    }
    for table in ["automations", "off_peak_tasks"] {
        if !has_table(db, table)? {
            continue;
        }
        let rows: Vec<(String, String)> = db.prepare(&format!("SELECT DISTINCT workspace_key,workspace_path FROM {table}"))?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
        for (wk, wp) in rows {
            let host = c.host_id.clone().unwrap_or_else(|| host_for_workspace(&wk).0);
            let p = unique_root_project(db, &host, &wp)?;
            db.execute(&format!("UPDATE {table} SET host_id=?,project_id=?,additional_directories='[]' WHERE workspace_key=?"), params![host, p, wk])?;
        }
    }
    FIRST_PROJECT_MIGRATION.with(|f| f.set(true));
    Ok(())
}

/// 0006 correction: soft-delete the unedited system default container created by the first migration.
pub fn migrate_default_workspace_tasks(db: &Connection) -> Result<()> {
    let c = ctx();
    let ids: Vec<String> = db
        .prepare("SELECT p.project_id FROM projects p JOIN project_roots r USING(project_id) WHERE p.host_id=? AND p.deleted=0 AND p.name_overridden=0 AND p.updated_at=p.created_at AND p.created_at<=(SELECT applied_at FROM schema_migration WHERE id='0005_projects') AND (SELECT count(*) FROM project_roots other WHERE other.project_id=p.project_id)=1 AND replace(r.root_path, char(92), '/') GLOB '*/.zcode/workspace/default'")?
        .query_map([c.host()], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    let now = c.now();
    for id in ids {
        db.execute("UPDATE tasks SET project_id=NULL WHERE project_id=? AND host_id=?", params![id, c.host()])?;
        db.execute("UPDATE projects SET deleted=1,deleted_at=?,updated_at=? WHERE project_id=?", params![now, now, id])?;
    }
    Ok(())
}

/// 0007: seed the mixed local-project / remote-entry order, only when 0005 ran in this same migrate call.
pub fn migrate_initial_workspace_order(db: &Connection) -> Result<()> {
    if !FIRST_PROJECT_MIGRATION.with(|f| f.get()) {
        return Ok(());
    }
    let c = ctx();
    if c.host() != "local" {
        return Ok(());
    }
    let mut position = 0i64;
    let mut assigned: Vec<String> = vec![];
    for w in &c.last_workspace_session {
        if s(w, "kind").as_deref() == Some("remote") {
            let legacy = serde_json::to_string(w)?;
            if assigned.contains(&legacy) {
                continue;
            }
            assigned.push(legacy.clone());
            let n = db.execute("UPDATE remote_project_entries SET initial_position=? WHERE legacy_workspace_json=?", params![position, legacy])?;
            if n > 0 {
                position += 1;
            }
        } else {
            let path = s(w, "workspacePath").unwrap_or_default();
            let pid: Option<String> = db.query_row("SELECT p.project_id FROM projects p JOIN project_roots r ON r.project_id=p.project_id WHERE p.host_id='local' AND p.deleted=0 AND r.root_path=?", [path], |r| r.get(0)).optional()?;
            let Some(pid) = pid else { continue };
            if assigned.contains(&pid) {
                continue;
            }
            assigned.push(pid.clone());
            db.execute("UPDATE projects SET position=? WHERE project_id=?", params![position, pid])?;
            position += 1;
        }
    }
    Ok(())
}

// ---- legacy-tasks.ts ----
/// Initialize legacy task identity.
pub fn initialize_legacy_task_identity(db: &Connection, assign_project: bool, owner: Option<&str>) -> Result<()> {
    if !has_table(db, "tasks")? {
        return Ok(());
    }
    let rows: Vec<(String, String, String, Option<String>)> = db
        .prepare("SELECT workspace_key,workspace_path,task_id,project_id FROM tasks WHERE host_id IS NULL")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<std::result::Result<_, _>>()?;
    for (wk, wp, tid, pid) in rows {
        let host = ensure_host(db, &wk, owner)?;
        let project = match pid {
            Some(p) => Some(p),
            None if assign_project => unique_root_project(db, &host, &wp)?,
            None => None,
        };
        db.execute(
            "UPDATE tasks SET host_id=?,root_path=workspace_path,project_id=?,
    cli_title=title,cli_title_source=CASE WHEN title_overridden=1 THEN 'custom' ELSE 'default' END,
    cli_created_at=created_at,cli_updated_at=updated_at,
    cli_last_outcome=CASE WHEN task_status='error' THEN 'error' WHEN task_status='interrupted' THEN 'interrupted' WHEN task_status='completed' THEN 'completed' ELSE NULL END,
    cli_deleted=0,handoff_pending=handoff_pending | ? | CASE WHEN deleted=1 THEN 1 ELSE 0 END | CASE WHEN title_overridden=1 THEN 2 ELSE 0 END
    WHERE workspace_key=? AND task_id=? AND host_id IS NULL",
            params![host, project, if assign_project { OWNERSHIP_DECIDED } else { 0 }, wk, tid],
        )?;
    }
    Ok(())
}

fn initialize_legacy_definitions(db: &Connection, owner: Option<&str>) -> Result<()> {
    for table in ["automations", "off_peak_tasks"] {
        if !has_table(db, table)? {
            continue;
        }
        let rows: Vec<(String, String, Option<String>)> = db
            .prepare(&format!("SELECT DISTINCT workspace_key,workspace_path,project_id FROM {table} WHERE host_id IS NULL"))?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<std::result::Result<_, _>>()?;
        for (wk, wp, pid) in rows {
            let host = ensure_host(db, &wk, owner)?;
            let project = match pid {
                Some(p) => Some(p),
                None => unique_root_project(db, &host, &wp)?,
            };
            db.execute(&format!("UPDATE {table} SET host_id=?,project_id=?,additional_directories=coalesce(additional_directories,'[]') WHERE workspace_key=? AND workspace_path=? AND host_id IS NULL"), params![host, project, wk, wp])?;
        }
    }
    Ok(())
}

/// reconcileLegacy: runs every startup in its own write transaction (idempotent).
pub fn reconcile_legacy(db: &Connection, owner: Option<&str>) -> Result<()> {
    db.execute_batch("BEGIN IMMEDIATE")?;
    let r = (|| -> Result<()> {
        ensure_host(db, "local", owner)?;
        initialize_legacy_task_identity(db, true, owner)?;
        initialize_legacy_definitions(db, owner)?;
        if has_table(db, "tasks")? {
            db.execute_batch(&format!(
                "UPDATE tasks SET handoff_pending=handoff_pending | {HANDOFF_DELETE} WHERE deleted=1 AND coalesce(cli_deleted,0)=0;
        UPDATE tasks SET handoff_pending=handoff_pending | {HANDOFF_TITLE}
        WHERE title_overridden=1 AND (coalesce(cli_title_source,'')<>'custom' OR coalesce(cli_title,'')<>title);"
            ))?;
        }
        Ok(())
    })();
    match r {
        Ok(()) => {
            db.execute_batch("COMMIT")?;
            Ok(())
        }
        Err(e) => {
            if !db.is_autocommit() {
                let _ = db.execute_batch("ROLLBACK");
            }
            Err(e)
        }
    }
}

/// admitTaskIdentity: new-version insert identity + first ownership; shares the caller's write transaction.
pub fn admit_task_identity(db: &Connection, workspace_path: &str, workspace_identity: Option<&str>, task_id: &str, owner: Option<&str>) -> Result<()> {
    let key = resolve_workspace_key(workspace_path, workspace_identity);
    let host = ensure_host(db, &key, owner)?;
    let project = unique_root_project(db, &host, workspace_path)?;
    db.execute("UPDATE tasks SET host_id=?,root_path=workspace_path,project_id=?,handoff_pending=handoff_pending | ? WHERE workspace_key=? AND task_id=? AND host_id IS NULL", params![host, project, OWNERSHIP_DECIDED, key, task_id])?;
    Ok(())
}
