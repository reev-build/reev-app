//! Project service (channel `project`): virtual projects over SQLite (`hosts`, `projects`,
//! `project_roots`, plus the `project_*` columns on the shared `tasks` table), ported from
//! `project/index.ts` + `project-storage/project-repository.ts` + `schema.ts`.
//! Errors carry the original `project.*` codes as their message.
use crate::{ServiceError, ServiceResult};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Map, Value};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

pub const OWNERSHIP_DECIDED: i64 = 8;
const ZCODE_AGENT_PROVIDER: &str = "glm";

const PROJECT_SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS hosts (
 host_id TEXT PRIMARY KEY, kind TEXT NOT NULL, target_json TEXT, membership_id TEXT,
 position INTEGER NOT NULL DEFAULT 0, last_connection_status TEXT, last_connection_error TEXT, last_opened_at INTEGER);
CREATE TABLE IF NOT EXISTS projects (
 project_id TEXT PRIMARY KEY, host_id TEXT NOT NULL REFERENCES hosts(host_id), name TEXT NOT NULL,
 name_overridden INTEGER NOT NULL DEFAULT 0, position INTEGER NOT NULL, pinned INTEGER NOT NULL DEFAULT 0,
 pinned_at INTEGER, deleted INTEGER NOT NULL DEFAULT 0, deleted_at INTEGER,
 created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS project_roots (
 project_id TEXT NOT NULL REFERENCES projects(project_id) ON DELETE CASCADE,
 root_path TEXT NOT NULL, position INTEGER NOT NULL, is_primary INTEGER NOT NULL DEFAULT 0,
 PRIMARY KEY(project_id,root_path));
CREATE UNIQUE INDEX IF NOT EXISTS idx_projects_host_name ON projects(host_id,name) WHERE deleted=0;
CREATE TABLE IF NOT EXISTS remote_project_entries (
 entry_id TEXT PRIMARY KEY, host_id TEXT NOT NULL REFERENCES hosts(host_id) ON DELETE CASCADE,
 remote_project_id TEXT, cached_name TEXT NOT NULL, cached_roots_json TEXT NOT NULL DEFAULT '[]',
 legacy_workspace_json TEXT, last_synced_at INTEGER, UNIQUE(host_id,remote_project_id));
";

const TASK_PROJECT_COLUMNS: &[(&str, &str)] = &[
    ("host_id", "TEXT"),
    ("root_path", "TEXT"),
    ("project_id", "TEXT"),
    ("execution_directories", "TEXT"),
    ("sort_order", "INTEGER"),
    ("cli_title", "TEXT"),
    ("handoff_pending", "INTEGER NOT NULL DEFAULT 0"),
    ("cli_title_source", "TEXT"),
    ("cli_created_at", "INTEGER"),
    ("cli_updated_at", "INTEGER"),
    ("cli_last_outcome", "TEXT"),
    ("cli_deleted", "INTEGER"),
    ("archived_at", "INTEGER"),
];

fn perr<T>(code: &str) -> ServiceResult<T> {
    Err(ServiceError::Project(code.to_string()))
}
fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}
fn uuid4() -> String {
    let mut b = [0u8; 16];
    rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}
fn is_uuid(s: &str) -> bool {
    s.len() == 36 && s.chars().enumerate().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { c == '-' } else { c.is_ascii_hexdigit() })
}

/// Lexical normalisation like node `path.normalize` (posix): collapse `.`/`..`/repeated slashes.
pub fn normalize(p: &str) -> String {
    let abs = p.starts_with('/');
    let mut out: Vec<&str> = vec![];
    for seg in p.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if out.last().is_some_and(|l| *l != "..") {
                    out.pop();
                } else if !abs {
                    out.push("..");
                }
            }
            s => out.push(s),
        }
    }
    let joined = out.join("/");
    if abs { format!("/{joined}") } else if joined.is_empty() { ".".into() } else { joined }
}
fn is_absolute(p: &str) -> bool {
    p.starts_with('/') || (p.len() > 2 && p.as_bytes()[1] == b':' && (p.as_bytes()[2] == b'\\' || p.as_bytes()[2] == b'/'))
}
fn basename(p: &str) -> String {
    Path::new(p.trim_end_matches('/')).components().filter_map(|c| match c { Component::Normal(s) => Some(s.to_string_lossy().to_string()), _ => None }).next_back().unwrap_or_default()
}

pub struct ProjectService {
    conn: Mutex<Connection>,
    owner_host: String,
    workspace_dir: PathBuf,
    flights: Mutex<()>,
}

fn table_exists(c: &Connection, t: &str) -> ServiceResult<bool> {
    Ok(c.query_row("SELECT 1 FROM sqlite_master WHERE type='table' AND name=?", [t], |_| Ok(())).optional()?.is_some())
}

/// Idempotent: project tables + project columns on `tasks` when that table exists (same as migration 0005/0008).
pub fn add_project_schema(c: &Connection) -> ServiceResult<()> {
    c.execute_batch(PROJECT_SCHEMA_SQL)?;
    if table_exists(c, "tasks")? {
        let mut st = c.prepare("PRAGMA table_info(tasks)")?;
        let have: Vec<String> = st.query_map([], |r| r.get::<_, String>(1))?.collect::<Result<_, _>>()?;
        drop(st);
        for (col, def) in TASK_PROJECT_COLUMNS {
            if !have.iter().any(|h| h == col) {
                c.execute_batch(&format!("ALTER TABLE tasks ADD COLUMN {col} {def}"))?;
            }
        }
        c.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_tasks_project ON tasks(project_id,archived,cli_updated_at DESC) WHERE deleted=0;
             CREATE INDEX IF NOT EXISTS idx_tasks_archive_scan ON tasks(host_id, archived, pinned, cli_updated_at) WHERE deleted=0 AND coalesce(cli_deleted,0)=0;
             CREATE INDEX IF NOT EXISTS idx_tasks_auto_delete ON tasks(host_id, cli_updated_at) WHERE archived=1 AND deleted=0 AND pinned=0;",
        )?;
    }
    Ok(())
}

fn tx<T>(c: &Connection, write: bool, f: impl FnOnce() -> ServiceResult<T>) -> ServiceResult<T> {
    c.execute_batch(if write { "BEGIN IMMEDIATE" } else { "BEGIN" })?;
    match f() {
        Ok(v) => {
            c.execute_batch("COMMIT")?;
            Ok(v)
        }
        Err(e) => {
            let _ = c.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

fn read_projects(c: &Connection, include_deleted: bool) -> ServiceResult<Vec<Value>> {
    let mut roots_q = c.prepare("SELECT project_id,root_path,position,is_primary FROM project_roots ORDER BY position,root_path")?;
    let roots: Vec<(String, String, i64, i64)> = roots_q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
    let sql = format!("SELECT project_id,host_id,name,name_overridden,position,pinned,deleted,created_at,updated_at FROM projects {} ORDER BY position,project_id", if include_deleted { "" } else { "WHERE deleted=0" });
    let mut q = c.prepare(&sql)?;
    let rows = q.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?, r.get::<_, i64>(4)?, r.get::<_, i64>(5)?, r.get::<_, i64>(6)?, r.get::<_, i64>(7)?, r.get::<_, i64>(8)?))
    })?;
    let mut out = vec![];
    for row in rows {
        let (id, host, name, ov, pos, pin, del, ca, ua) = row?;
        let rs: Vec<Value> = roots.iter().filter(|r| r.0 == id).map(|r| json!({"rootPath": r.1, "position": r.2, "isPrimary": r.3 == 1})).collect();
        out.push(json!({"id": id, "hostId": host, "name": name, "nameOverridden": ov == 1, "position": pos, "pinned": pin == 1, "deleted": del == 1, "createdAt": ca, "updatedAt": ua, "roots": rs}));
    }
    Ok(out)
}
fn require_project(c: &Connection, id: &str) -> ServiceResult<Value> {
    read_projects(c, true)?.into_iter().find(|p| p["id"] == id).map_or_else(|| perr("project.not-found"), Ok)
}
fn root_paths(p: &Value) -> Vec<String> {
    p["roots"].as_array().map(|a| a.iter().filter_map(|r| r["rootPath"].as_str().map(String::from)).collect()).unwrap_or_default()
}
fn task_key(t: &Value) -> ServiceResult<(String, String, String)> {
    let path = t.get("workspacePath").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map_or_else(|| perr("project.invalid-task"), |s| Ok(s.to_string()))?;
    let task_id = t.get("taskId").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map_or_else(|| perr("project.invalid-task"), |s| Ok(s.to_string()))?;
    let key = t.get("workspaceIdentity").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| path.clone());
    Ok((path, key, task_id))
}

struct TaskRow {
    host_id: Option<String>,
    root_path: Option<String>,
    project_id: Option<String>,
    exec_dirs: Option<String>,
}
fn read_task(c: &Connection, key: &str, task_id: &str) -> ServiceResult<Option<TaskRow>> {
    if !table_exists(c, "tasks")? {
        return Ok(None);
    }
    Ok(c.query_row("SELECT host_id,root_path,project_id,execution_directories FROM tasks WHERE workspace_key=? AND task_id=?", params![key, task_id], |r| {
        Ok(TaskRow { host_id: r.get(0)?, root_path: r.get(1)?, project_id: r.get(2)?, exec_dirs: r.get(3)? })
    }).optional()?)
}

impl ProjectService {
    /// `db_path`: the host SQLite file shared with the sessions index. `workspace_dir`: default cwd root.
    pub fn open(db_path: &Path, workspace_dir: PathBuf, owner_host: Option<String>) -> ServiceResult<Self> {
        if let Some(p) = db_path.parent() {
            std::fs::create_dir_all(p)?;
        }
        Self::from_connection(Connection::open(db_path)?, workspace_dir, owner_host)
    }
    pub fn from_connection(conn: Connection, workspace_dir: PathBuf, owner_host: Option<String>) -> ServiceResult<Self> {
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;")?;
        add_project_schema(&conn)?;
        Ok(Self { conn: Mutex::new(conn), owner_host: owner_host.unwrap_or_else(|| "local".into()), workspace_dir, flights: Mutex::new(()) })
    }
    fn remote_owner(&self) -> bool {
        self.owner_host != "local"
    }
    fn db(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn assert_remote_roots(&self, roots: &[String], prev: Option<&Value>) -> ServiceResult<()> {
        if !self.remote_owner() {
            return Ok(());
        }
        if roots.len() != 1 {
            return perr("project.remote-single-root-required");
        }
        if let Some(p) = prev {
            let pr = root_paths(p);
            if pr.len() != 1 || pr[0] != roots[0] {
                return perr("project.remote-root-immutable");
            }
        }
        Ok(())
    }
    fn assert_remote_task_dirs(&self, project: Option<&Value>, workspace_path: &str, extra: &[String]) -> ServiceResult<()> {
        if !self.remote_owner() {
            return Ok(());
        }
        let Some(p) = project else { return perr("project.remote-project-required") };
        let roots = root_paths(p);
        self.assert_remote_roots(&roots, None)?;
        if !extra.is_empty() {
            return perr("project.remote-single-root-required");
        }
        if roots.first().map(String::as_str) != Some(workspace_path) {
            return perr("project.cwd-not-in-roots");
        }
        Ok(())
    }

    fn ensure_host(&self, c: &Connection) -> ServiceResult<()> {
        c.execute("INSERT OR IGNORE INTO hosts(host_id,kind,position) VALUES(?,?,(SELECT count(*) FROM hosts))", params![self.owner_host, if self.remote_owner() { "server" } else { "local" }])?;
        Ok(())
    }

    // ---- directory + status probes -------------------------------------------------
    fn primary_status(path: &str) -> &'static str {
        match std::fs::metadata(path) {
            Ok(m) if m.is_dir() => "available",
            Ok(_) => "missing",
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => "missing",
            Err(_) => "unavailable",
        }
    }
    fn with_statuses(mut projects: Vec<Value>) -> Vec<Value> {
        let mut cache: std::collections::HashMap<String, &'static str> = Default::default();
        for p in &mut projects {
            if p["deleted"] == json!(true) {
                continue;
            }
            let primary = p["roots"].as_array().and_then(|a| a.iter().find(|r| r["isPrimary"] == json!(true))).and_then(|r| r["rootPath"].as_str()).map(String::from);
            if let Some(pp) = primary {
                let st = *cache.entry(pp.clone()).or_insert_with(|| Self::primary_status(&pp));
                p["primaryRootStatus"] = json!(st);
            }
        }
        projects
    }

    pub fn read_directory(&self, params: &Value) -> ServiceResult<Value> {
        strict(params, &["hostId", "path", "includeHidden"])?;
        if let Some(h) = params.get("hostId").and_then(|v| v.as_str()) {
            if h != self.owner_host {
                return perr("project.host-offline");
            }
        }
        let path = match params.get("path").and_then(|v| v.as_str()) {
            Some(p) if !p.is_empty() => p.to_string(),
            Some(_) => return perr("project.invalid-params"),
            None => crate::paths::home_dir().to_string_lossy().to_string(),
        };
        if !is_absolute(&path) {
            return perr("project.absolute-path-required");
        }
        let path = normalize(&path);
        let hidden = params.get("includeHidden").and_then(|v| v.as_bool()).unwrap_or(false);
        let mut entries = vec![];
        for e in std::fs::read_dir(&path)? {
            let e = e?;
            let name = e.file_name().to_string_lossy().to_string();
            if !hidden && name.starts_with('.') {
                continue;
            }
            let ft = e.file_type()?;
            let is_link = ft.is_symlink();
            let is_dir = if is_link { std::fs::metadata(e.path()).map(|m| m.is_dir()).unwrap_or(false) } else { ft.is_dir() };
            entries.push(json!({"name": name, "path": e.path().to_string_lossy(), "type": if is_dir {"directory"} else {"file"}, "isSymbolicLink": is_link}));
        }
        entries.sort_by(|a, b| (a["type"] != json!("directory"), a["name"].as_str().map(str::to_lowercase)).cmp(&(b["type"] != json!("directory"), b["name"].as_str().map(str::to_lowercase))));
        Ok(json!({"path": path, "entries": entries}))
    }

    pub fn read_projects(&self, params: &Value) -> ServiceResult<Value> {
        self.route(params)?;
        let inc = params.get("includeDeleted").and_then(|v| v.as_bool()).unwrap_or(false);
        let c = self.db();
        let p = tx(&c, false, || read_projects(&c, inc))?;
        Ok(Value::Array(Self::with_statuses(self.own(p))))
    }
    fn route(&self, params: &Value) -> ServiceResult<()> {
        match params.get("hostId").and_then(|v| v.as_str()) {
            Some(h) if h != self.owner_host => perr("project.host-offline"),
            _ => Ok(()),
        }
    }
    fn own(&self, p: Vec<Value>) -> Vec<Value> {
        p.into_iter().filter(|x| x["hostId"] == json!(self.owner_host)).collect()
    }

    fn read_tasks(&self, c: &Connection) -> ServiceResult<Vec<Value>> {
        if !table_exists(c, "tasks")? {
            return Ok(vec![]);
        }
        let mut q = c.prepare("SELECT task_id,root_path,workspace_key,workspace_identity,title,title_overridden,cli_title,cli_title_source,cli_created_at,cli_updated_at,cli_last_outcome,pinned,archived,unread_at,project_id,host_id,meta_json FROM tasks WHERE provider=? AND deleted=0 AND coalesce(cli_deleted,0)=0 AND cli_created_at IS NOT NULL ORDER BY cli_updated_at DESC,task_id")?;
        let rows = q.query_map([ZCODE_AGENT_PROVIDER], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, String>(4)?, r.get::<_, i64>(5)?, r.get::<_, Option<String>>(6)?, r.get::<_, Option<String>>(7)?, r.get::<_, i64>(8)?, r.get::<_, i64>(9)?, r.get::<_, Option<String>>(10)?, r.get::<_, i64>(11)?, r.get::<_, i64>(12)?, r.get::<_, Option<i64>>(13)?, r.get::<_, Option<String>>(14)?, r.get::<_, Option<String>>(15)?, r.get::<_, String>(16)?))
        })?;
        let mut out = vec![];
        for row in rows {
            let (task_id, root, key, ident, title, tov, cli_title, tsrc, ca, ua, outcome, pin, arch, unread, proj, host, meta) = row?;
            if host.as_deref() != Some(self.owner_host.as_str()) {
                continue;
            }
            let mut m: Map<String, Value> = serde_json::from_str::<Value>(&meta).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default();
            m.entry("traceId").or_insert_with(|| json!(uuid4()));
            m.insert("taskId".into(), json!(task_id));
            m.insert("workspacePath".into(), json!(root.unwrap_or_default()));
            if ident.as_deref() == Some(key.as_str()) {
                m.insert("workspaceIdentity".into(), json!(key));
            }
            m.insert("title".into(), json!(if tov == 1 { title } else { cli_title.unwrap_or_default() }));
            m.insert("titleOverridden".into(), json!(tov == 1 || tsrc.as_deref() == Some("custom")));
            m.insert("createdAt".into(), json!(ca));
            m.insert("updatedAt".into(), json!(ua));
            match outcome.as_deref() {
                Some("error") => {
                    m.insert("status".into(), json!("error"));
                }
                Some(_) => {
                    m.insert("status".into(), json!("completed"));
                }
                None => {
                    m.remove("status");
                }
            }
            m.entry("mode").or_insert(json!("default"));
            m.insert("pinned".into(), json!(pin == 1));
            m.insert("archived".into(), json!(arch == 1));
            if let Some(u) = unread {
                m.insert("unreadAt".into(), json!(u));
            }
            m.insert("projectId".into(), proj.map(Value::String).unwrap_or(Value::Null));
            m.insert("hostId".into(), json!(host));
            out.push(Value::Object(m));
        }
        Ok(out)
    }

    pub fn read_tree(&self, params: &Value) -> ServiceResult<Value> {
        self.route(params)?;
        let inc = params.get("includeDeleted").and_then(|v| v.as_bool()).unwrap_or(false);
        let inc_tasks = params.get("includeDeletedTasks").and_then(|v| v.as_bool()).unwrap_or(false);
        let c = self.db();
        let (projects, tasks, deleted) = tx(&c, false, || {
            let p = self.own(read_projects(&c, inc)?);
            let t = self.read_tasks(&c)?;
            let d = if inc_tasks && table_exists(&c, "tasks")? {
                let mut q = c.prepare("SELECT task_id,workspace_path,workspace_identity,host_id FROM tasks WHERE host_id=? AND (deleted=1 OR coalesce(cli_deleted,0)=1)")?;
                let rows = q.query_map([&self.owner_host], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, String>(3)?)))?;
                let mut v = vec![];
                for r in rows {
                    let (id, path, ident, host) = r?;
                    let mut o = json!({"taskId": id, "workspacePath": path, "hostId": host});
                    if let Some(i) = ident {
                        o["workspaceIdentity"] = json!(i);
                    }
                    v.push(o);
                }
                Some(v)
            } else {
                None
            };
            Ok((p, t, d))
        })?;
        let mut out = json!({"projects": Self::with_statuses(projects), "tasks": tasks});
        if let Some(d) = deleted {
            out["deletedTasks"] = json!(d);
        }
        Ok(out)
    }

    pub fn save_project(&self, input: &Value) -> ServiceResult<Value> {
        strict(input, &["id", "hostId", "restoreProjectId", "name", "defaultName", "roots", "primaryRoot", "pinned"])?;
        if input.get("id").is_some() && input.get("restoreProjectId").is_some() {
            return perr("project.ambiguous-save");
        }
        if input.get("restoreProjectId").is_some() && input.get("roots").is_none() {
            return perr("project.restore-roots-required");
        }
        self.route(input)?;
        let roots_in: Option<Vec<String>> = match input.get("roots") {
            None => None,
            Some(Value::Array(a)) => {
                let mut v: Vec<String> = vec![];
                for r in a {
                    let s = r.as_str().filter(|s| !s.is_empty()).map_or_else(|| perr("project.invalid-params"), |s| Ok(s.to_string()))?;
                    if !is_absolute(&s) {
                        return perr("project.absolute-path-required");
                    }
                    let n = normalize(&s);
                    if !v.contains(&n) {
                        v.push(n);
                    }
                }
                Some(v)
            }
            _ => return perr("project.invalid-params"),
        };
        for r in roots_in.iter().flatten() {
            if !std::fs::metadata(r).map(|m| m.is_dir()).unwrap_or(false) {
                return perr("project.directory-required");
            }
        }
        let primary_in = input.get("primaryRoot").and_then(|v| v.as_str()).map(normalize);
        let c = self.db();
        let r = tx(&c, true, || {
            self.ensure_host(&c)?;
            let old_id = input.get("id").or_else(|| input.get("restoreProjectId")).and_then(|v| v.as_str());
            let old = old_id.map(|i| require_project(&c, i)).transpose()?;
            if input.get("id").is_some() && old.as_ref().is_some_and(|o| o["deleted"] == json!(true)) {
                return perr("project.deleted");
            }
            if let Some(o) = &old {
                if o["hostId"] != json!(self.owner_host) {
                    return perr("project.cross-host-move");
                }
            }
            let roots: Vec<String> = roots_in.clone().unwrap_or_else(|| old.as_ref().map(root_paths).unwrap_or_default());
            self.assert_remote_roots(&roots, old.as_ref())?;
            if input.get("restoreProjectId").is_some() {
                let o = old.as_ref();
                let orp = o.map(root_paths).unwrap_or_default();
                if !o.is_some_and(|o| o["deleted"] == json!(true)) || roots.len() != orp.len() || roots.iter().any(|r| !orp.contains(r)) {
                    return perr("project.restore-roots-mismatch");
                }
            }
            let primary = primary_in.clone().or_else(|| {
                old.as_ref().and_then(|o| o["roots"].as_array().and_then(|a| a.iter().find(|r| r["isPrimary"] == json!(true) && roots.iter().any(|x| Some(x.as_str()) == r["rootPath"].as_str())).and_then(|r| r["rootPath"].as_str().map(String::from))))
            }).or_else(|| roots.first().cloned());
            if let Some(p) = &primary {
                if !roots.contains(p) {
                    return perr("project.invalid-primary-root");
                }
            }
            let id = old.as_ref().and_then(|o| o["id"].as_str().map(String::from)).unwrap_or_else(uuid4);
            let name_in = input.get("name").and_then(|v| v.as_str());
            let overridden = match name_in {
                Some(n) => !n.trim().is_empty(),
                None => old.as_ref().is_some_and(|o| o["nameOverridden"] == json!(true)),
            };
            let old_name = old.as_ref().and_then(|o| o["name"].as_str().map(String::from));
            let base = name_in.map(str::trim).filter(|s| !s.is_empty()).map(String::from)
                .or_else(|| if overridden { old_name.clone() } else { None })
                .or_else(|| roots.first().map(|r| basename(r)).filter(|s| !s.is_empty()))
                .or_else(|| input.get("defaultName").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()).map(String::from))
                .or(old_name)
                .unwrap_or_else(|| "New project".into());
            let mut name = base.clone();
            let mut suffix = 2;
            while c.query_row("SELECT 1 FROM projects WHERE host_id=? AND name=? AND deleted=0 AND project_id<>?", params![self.owner_host, name, id], |_| Ok(())).optional()?.is_some() {
                name = format!("{base} ({suffix})");
                suffix += 1;
            }
            let now = now_ms();
            let pinned = input.get("pinned").and_then(|v| v.as_bool()).or_else(|| old.as_ref().map(|o| o["pinned"] == json!(true))).unwrap_or(false);
            c.execute("INSERT INTO projects(project_id,host_id,name,name_overridden,position,pinned,pinned_at,created_at,updated_at)
              VALUES(?,?,?,?,(SELECT coalesce(min(position),1)-1 FROM projects WHERE host_id=?),?,?,?,?)
              ON CONFLICT(project_id) DO UPDATE SET name=excluded.name,name_overridden=excluded.name_overridden,
              pinned=excluded.pinned,pinned_at=excluded.pinned_at,deleted=0,deleted_at=NULL,updated_at=excluded.updated_at",
              params![id, self.owner_host, name, overridden as i64, self.owner_host, pinned as i64, if pinned { Some(now) } else { None }, now, now])?;
            c.execute("DELETE FROM project_roots WHERE project_id=?", [&id])?;
            for (pos, root) in roots.iter().enumerate() {
                c.execute("INSERT INTO project_roots(project_id,root_path,position,is_primary) VALUES(?,?,?,?)", params![id, root, pos as i64, (Some(root) == primary.as_ref()) as i64])?;
            }
            require_project(&c, &id)
        })?;
        Ok(r)
    }

    pub fn delete_project(&self, id: &str, host: Option<&str>) -> ServiceResult<()> {
        if host.is_some_and(|h| h != self.owner_host) {
            return perr("project.host-offline");
        }
        let now = now_ms();
        self.db().execute("UPDATE projects SET deleted=1,deleted_at=?,updated_at=? WHERE project_id=? AND deleted=0 AND host_id=?", params![now, now, id, self.owner_host])?;
        Ok(())
    }

    pub fn move_task(&self, input: &Value) -> ServiceResult<()> {
        self.route(input)?;
        let task = input.get("task").cloned().unwrap_or(Value::Null);
        let (path, key, task_id) = task_key(&task)?;
        let pid = input.get("projectId").and_then(|v| v.as_str()).map_or_else(|| perr("project.invalid-params"), Ok)?;
        let add = input.get("addMissingRoot").and_then(|v| v.as_bool()).unwrap_or(false);
        if add && !std::fs::metadata(&path).map(|m| m.is_dir()).unwrap_or(false) {
            return perr("project.directory-required");
        }
        let c = self.db();
        tx(&c, true, || {
            let project = require_project(&c, pid)?;
            if project["deleted"] == json!(true) {
                return perr("project.deleted");
            }
            let Some(t) = read_task(&c, &key, &task_id)? else { return perr("project.task-not-found") };
            if project["hostId"] != json!(self.owner_host) || t.host_id.as_deref() != project["hostId"].as_str() {
                return perr("project.cross-host-move");
            }
            let root = t.root_path.clone().unwrap_or_default();
            self.assert_remote_task_dirs(Some(&project), &root, &[])?;
            let roots = root_paths(&project);
            if !roots.contains(&root) {
                if !add {
                    return perr("project.root-confirmation-required");
                }
                c.execute("INSERT INTO project_roots(project_id,root_path,position,is_primary) VALUES(?,?,?,?)", params![pid, root, roots.len() as i64, (roots.is_empty()) as i64])?;
            }
            c.execute("UPDATE tasks SET project_id=?,handoff_pending=handoff_pending | ? WHERE workspace_key=? AND task_id=?", params![pid, OWNERSHIP_DECIDED, key, task_id])?;
            let _ = path;
            Ok(())
        })
    }

    pub fn reorder_projects(&self, ids: &[String], host: Option<&str>) -> ServiceResult<()> {
        if host.is_some_and(|h| h != self.owner_host) {
            return perr("project.host-offline");
        }
        let c = self.db();
        tx(&c, true, || {
            let set: std::collections::HashSet<&String> = ids.iter().collect();
            if set.len() != ids.len() {
                return perr("project.duplicate-order");
            }
            for (pos, id) in ids.iter().enumerate() {
                if require_project(&c, id)?["hostId"] != json!(self.owner_host) {
                    return perr("project.cross-host-move");
                }
                c.execute("UPDATE projects SET position=? WHERE project_id=?", params![pos as i64, id])?;
            }
            Ok(())
        })
    }

    fn resolve_dirs(&self, c: &Connection, task: &Value) -> ServiceResult<Value> {
        let (path, key, task_id) = task_key(task)?;
        let row = read_task(c, &key, &task_id)?;
        if let Some(r) = &row {
            if r.host_id.as_deref() != Some(self.owner_host.as_str()) {
                return perr("project.host-mismatch");
            }
        }
        let workspace_path = row.as_ref().and_then(|r| r.root_path.clone()).unwrap_or(path);
        let project = match row.as_ref().and_then(|r| r.project_id.clone()) {
            Some(p) => Some(require_project(c, &p)?),
            None => None,
        };
        if let Some(p) = &project {
            if p["hostId"].as_str() != row.as_ref().and_then(|r| r.host_id.as_deref()) {
                return perr("project.host-mismatch");
            }
        }
        let exec: Option<Vec<String>> = match row.as_ref().and_then(|r| r.exec_dirs.clone()) {
            Some(s) => Some(serde_json::from_str::<Vec<String>>(&s).map_err(|_| ServiceError::Project("project.invalid-execution-directories".into()))?),
            None => None,
        };
        self.assert_remote_task_dirs(project.as_ref(), &workspace_path, exec.as_deref().unwrap_or(&[]))?;
        let additional = exec.unwrap_or_else(|| project.as_ref().map(|p| root_paths(p).into_iter().filter(|r| *r != workspace_path).collect()).unwrap_or_default());
        Ok(json!({"workspacePath": workspace_path, "projectId": project.map(|p| p["id"].clone()).unwrap_or(Value::Null), "additionalDirectories": additional}))
    }

    pub fn resolve_session_directories(&self, task: &Value, host: Option<&str>) -> ServiceResult<Value> {
        if host.is_some_and(|h| h != self.owner_host) {
            return perr("project.host-offline");
        }
        let c = self.db();
        tx(&c, false, || self.resolve_dirs(&c, task))
    }

    pub fn prepare_session(&self, params: &Value) -> ServiceResult<Value> {
        let draft = match params.get("draftId") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) if is_uuid(s) => Some(s.clone()),
            _ => return perr("project.invalid-params"),
        };
        let project_id = params.get("projectId").and_then(|v| v.as_str()).map(String::from);
        let reuse = params.get("reuseDraft").and_then(|v| v.as_bool()).unwrap_or(false);
        if (draft.is_some() && project_id.is_some()) || (reuse && draft.is_none()) {
            return perr("project.invalid-draft-target");
        }
        self.route(params)?;
        if self.remote_owner() && project_id.is_none() {
            return perr("project.remote-project-required");
        }
        let _flight = self.flights.lock().unwrap_or_else(|e| e.into_inner()); // serialises concurrent creations per host
        let Some(id) = project_id else {
            let dir = self.workspace_dir.join(match &draft {
                Some(d) => format!("draft-{d}"),
                None => format!("{}-{}", now_ms(), uuid4()),
            });
            if reuse {
                if !dir.is_dir() {
                    return perr("project.directory-required");
                }
            } else {
                std::fs::create_dir_all(&dir)?;
            }
            return Ok(json!({"workspacePath": dir.to_string_lossy(), "additionalDirectories": [], "projectId": Value::Null}));
        };
        let c = self.db();
        let mut project = tx(&c, false, || read_projects(&c, false))?.into_iter().find(|p| p["id"] == json!(id)).map_or_else(|| perr("project.not-found"), Ok)?;
        if self.remote_owner() && root_paths(&project).len() != 1 {
            return perr("project.remote-single-root-required");
        }
        if root_paths(&project).is_empty() {
            let dir = self.workspace_dir.join(&id);
            std::fs::create_dir_all(&dir)?;
            let p = dir.to_string_lossy().to_string();
            project = tx(&c, true, || {
                let pr = require_project(&c, &id)?;
                if pr["hostId"] != json!(self.owner_host) {
                    return perr("project.cross-host-move");
                }
                if pr["deleted"] == json!(true) {
                    return perr("project.deleted");
                }
                self.assert_remote_roots(std::slice::from_ref(&p), Some(&pr)).or_else(|e| if root_paths(&pr).is_empty() { Ok(()) } else { Err(e) })?;
                if root_paths(&pr).is_empty() {
                    c.execute("INSERT INTO project_roots(project_id,root_path,position,is_primary) VALUES(?,?,0,1)", params![id, p])?;
                    c.execute("UPDATE projects SET updated_at=? WHERE project_id=?", params![now_ms(), id])?;
                }
                require_project(&c, &id)
            })?;
        }
        let workspace_path = project["roots"].as_array().and_then(|a| a.iter().find(|r| r["isPrimary"] == json!(true))).and_then(|r| r["rootPath"].as_str()).map(String::from).map_or_else(|| perr("project.primary-root-missing"), Ok)?;
        match Self::primary_status(&workspace_path) {
            "available" => {}
            "missing" => return perr("project.primaryRootMissing"),
            _ => return perr("project.primaryRootUnavailable"),
        }
        if !tx(&c, false, || read_projects(&c, false))?.iter().any(|p| p["id"] == json!(id) && p["deleted"] == json!(false)) {
            return perr("project.not-found");
        }
        let additional: Vec<String> = root_paths(&project).into_iter().filter(|r| *r != workspace_path).collect();
        Ok(json!({"projectId": id, "workspacePath": workspace_path, "additionalDirectories": additional}))
    }

    /// Atomically reserve ownership before the CLI creates the task (original `reserveCreatedTask`).
    pub fn reserve_created_task(&self, task: &Value, project_id: Option<&str>, additional: Option<&[String]>) -> ServiceResult<Value> {
        let (path, key, task_id) = task_key(task)?;
        let ident = task.get("workspaceIdentity").and_then(|v| v.as_str()).map(String::from);
        let c = self.db();
        tx(&c, true, || {
            self.ensure_host(&c)?;
            if read_task(&c, &key, &task_id)?.is_none() {
                let project = project_id.map(|p| require_project(&c, p)).transpose()?;
                self.assert_remote_task_dirs(project.as_ref(), &path, additional.unwrap_or(&[]))?;
                if let Some(p) = &project {
                    if p["deleted"] == json!(true) && additional.is_none() {
                        return perr("project.deleted");
                    }
                    if p["hostId"] != json!(self.owner_host) {
                        return perr("project.cross-host-move");
                    }
                    if additional.is_none() && !root_paths(p).contains(&path) {
                        return perr("project.cwd-not-in-roots");
                    }
                }
                let meta = json!({"taskId": task_id, "traceId": format!("zcode-{task_id}"), "title": "", "workspacePath": path, "createdAt": 0, "updatedAt": 0, "mode": "default"});
                let mut meta = meta;
                if let Some(i) = &ident {
                    meta["workspaceIdentity"] = json!(i);
                }
                c.execute("INSERT INTO tasks(workspace_key,workspace_path,workspace_identity,task_id,created_at,updated_at,host_id,root_path,project_id,handoff_pending,execution_directories,meta_json) VALUES(?,?,?,?,0,0,?,?,?,?,?,?)",
                    params![key, path, ident, task_id, self.owner_host, path, project_id, OWNERSHIP_DECIDED, additional.map(|a| serde_json::to_string(a).unwrap_or_default()), meta.to_string()])?;
            }
            self.resolve_dirs(&c, task)
        })
    }

    /// Archive tasks whose CLI activity is older than `cutoff` (pinned and `active` excluded). Returns refs.
    pub fn archive_inactive(&self, cutoff: i64, active: &[(String, String)]) -> ServiceResult<Vec<Value>> {
        let c = self.db();
        tx(&c, true, || {
            if !table_exists(&c, "tasks")? {
                return Ok(vec![]);
            }
            let mut q = c.prepare("SELECT workspace_key,workspace_path,workspace_identity,task_id FROM tasks WHERE archived=0 AND pinned=0 AND deleted=0 AND coalesce(cli_deleted,0)=0 AND cli_updated_at < ? AND host_id=?")?;
            let rows: Vec<(String, String, Option<String>, String)> = q.query_map(params![cutoff, self.owner_host], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
            drop(q);
            let mut out = vec![];
            for (key, path, ident, id) in rows {
                if active.iter().any(|(k, t)| *k == key && *t == id) {
                    continue;
                }
                c.execute("UPDATE tasks SET archived=1, archived_at=? WHERE workspace_key=? AND task_id=?", params![now_ms(), key, id])?;
                out.push(task_ref(path, id, ident, &key));
            }
            Ok(out)
        })
    }

    /// Soft-delete archived tasks archived before `delete_cutoff`; `None` = "never" => no writes.
    pub fn delete_expired_archived(&self, delete_cutoff: Option<i64>, active: &[(String, String)]) -> ServiceResult<Vec<Value>> {
        let Some(cut) = delete_cutoff else { return Ok(vec![]) };
        let c = self.db();
        tx(&c, true, || {
            if !table_exists(&c, "tasks")? {
                return Ok(vec![]);
            }
            let mut q = c.prepare("SELECT workspace_key,workspace_path,workspace_identity,task_id FROM tasks WHERE host_id=? AND archived=1 AND pinned=0 AND deleted=0 AND coalesce(cli_deleted,0)=0 AND cli_created_at IS NOT NULL AND coalesce(archived_at, cli_updated_at) < ?")?;
            let rows: Vec<(String, String, Option<String>, String)> = q.query_map(params![self.owner_host, cut], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
            drop(q);
            let mut out = vec![];
            for (key, path, ident, id) in rows {
                if active.iter().any(|(k, t)| *k == key && *t == id) {
                    continue;
                }
                c.execute("UPDATE tasks SET deleted=1, handoff_pending=handoff_pending|1 WHERE workspace_key=? AND task_id=?", params![key, id])?;
                out.push(task_ref(path, id, ident, &key));
            }
            Ok(out)
        })
    }

    /// RPC dispatch (positional args as in the original proxy calls).
    pub fn call(&self, method: &str, a: &[Value]) -> ServiceResult<Value> {
        let obj = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        let s = |i: usize| a.get(i).and_then(|v| v.as_str());
        match method {
            "readDirectory" => self.read_directory(&obj(0)),
            "readProjects" => self.read_projects(&obj(0)),
            "readTree" => self.read_tree(&obj(0)),
            "saveProject" => self.save_project(&obj(0)),
            "deleteProject" => self.delete_project(s(0).ok_or_else(|| ServiceError::Project("project.invalid-params".into()))?, s(1)).map(|_| Value::Null),
            "moveTask" => self.move_task(&obj(0)).map(|_| Value::Null),
            "reorderProjects" => {
                let ids: Vec<String> = a.first().and_then(|v| v.as_array()).map(|x| x.iter().filter_map(|i| i.as_str().map(String::from)).collect()).ok_or_else(|| ServiceError::Project("project.invalid-params".into()))?;
                self.reorder_projects(&ids, s(1)).map(|_| Value::Null)
            }
            "prepareSession" => self.prepare_session(&obj(0)),
            "resolveSessionDirectories" => self.resolve_session_directories(&obj(0), s(1)),
            m => Err(ServiceError::UnknownMethod(format!("project.{m}"))),
        }
    }
}

fn task_ref(path: String, id: String, ident: Option<String>, key: &str) -> Value {
    let mut o = json!({"workspacePath": path, "taskId": id});
    if ident.as_deref() == Some(key) {
        o["workspaceIdentity"] = json!(key);
    }
    o
}

fn strict(v: &Value, allowed: &[&str]) -> ServiceResult<()> {
    match v {
        Value::Null => Ok(()),
        Value::Object(o) => {
            if o.keys().any(|k| !allowed.contains(&k.as_str())) {
                perr("project.invalid-params")
            } else {
                Ok(())
            }
        }
        _ => perr("project.invalid-params"),
    }
}

// ---------- project-storage/remote-policy.ts ----------

pub const REMOTE_SINGLE_ROOT_REQUIRED: &str = "project.remote-single-root-required";
pub const REMOTE_ROOT_IMMUTABLE: &str = "project.remote-root-immutable";
pub const REMOTE_PROJECT_REQUIRED: &str = "project.remote-project-required";
pub const CWD_NOT_IN_ROOTS: &str = "project.cwd-not-in-roots";

/// `!ownerHostId || ownerHostId === "local"`: only undefined/empty/"local" bypass (no trim).
fn bypasses_remote_policy(owner: Option<&str>) -> bool {
    match owner {
        None => true,
        Some(o) => o.is_empty() || o == "local",
    }
}

/// `assertRemoteProjectRoots`: remote projects keep exactly one root, and an existing project's
/// root cannot move (exact path comparison; the TS does not normalize).
pub fn assert_remote_project_roots(
    owner: Option<&str>,
    roots: &[String],
    previous: Option<&Value>,
) -> ServiceResult<()> {
    if bypasses_remote_policy(owner) {
        return Ok(());
    }
    if roots.len() != 1 {
        return perr(REMOTE_SINGLE_ROOT_REQUIRED);
    }
    if let Some(previous) = previous {
        let prev_roots = previous.get("roots").and_then(Value::as_array);
        let mismatch = match prev_roots {
            Some(pr) if pr.len() == 1 => {
                pr[0].get("rootPath").and_then(Value::as_str) != Some(roots[0].as_str())
            }
            _ => true,
        };
        if mismatch {
            return perr(REMOTE_ROOT_IMMUTABLE);
        }
    }
    Ok(())
}

/// `assertRemoteTaskDirectories` (new/move/restore share the constraint; fixed execution
/// configs cannot add a second directory to a remote session either).
pub fn assert_remote_task_directories(
    owner: Option<&str>,
    project: Option<&Value>,
    workspace_path: &str,
    additional_directories: &[String],
) -> ServiceResult<()> {
    if bypasses_remote_policy(owner) {
        return Ok(());
    }
    let Some(project) = project else {
        return perr(REMOTE_PROJECT_REQUIRED);
    };
    let empty: Vec<Value> = Vec::new();
    let roots: Vec<String> = project
        .get("roots")
        .and_then(Value::as_array)
        .unwrap_or(&empty)
        .iter()
        .filter_map(|r| r.get("rootPath").and_then(Value::as_str).map(str::to_string))
        .collect();
    assert_remote_project_roots(owner, &roots, None)?;
    if !additional_directories.is_empty() {
        return perr(REMOTE_SINGLE_ROOT_REQUIRED);
    }
    if roots.first().map(String::as_str) != Some(workspace_path) {
        return perr(CWD_NOT_IN_ROOTS);
    }
    Ok(())
}
