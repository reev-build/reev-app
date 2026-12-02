//! Task list source over `tasks` (taskIndexRepo.ts: queryTaskList, listTaskMetas, listDeletedTaskIds,
//! getTaskMeta, rowToMeta/readPresentation, search snippets). R4 default: one paged endpoint
//! (`limit`), no shard cache. Read-only: never writes the table.
use crate::error::Result;
use crate::identity::*;
use rusqlite::types::Value as Sql;
use rusqlite::{params_from_iter, Connection};
use serde_json::{Map, Value};

/// ZCodeTaskMeta as JSON (zod-parsed shape: only known keys survive, as `z.object` strips the rest).
pub type TaskMeta = Map<String, Value>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListKind {
    Pinned,
    Archived,
    Timeline,
    Active,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    Created,
    Updated,
}
#[derive(Debug, Clone)]
pub struct WorkspaceScope {
    pub workspace_path: String,
    pub workspace_identity: Option<String>,
    /// "project" | "conversation"
    pub workspace_purpose: Option<String>,
}
#[derive(Debug, Clone)]
pub struct TaskListQuery {
    pub kind: ListKind,
    pub workspace_scopes: Vec<WorkspaceScope>,
    pub sort_by: SortBy,
    pub search: Option<String>,
    /// JS number; only finite values > 0 limit (floored).
    pub limit: Option<f64>,
    /// `appendZCodeAgentIndexedProviderFilter`: `provider = ?`
    pub provider: Option<String>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct TaskListResult {
    pub items: Vec<TaskMeta>,
    pub total: i64,
    pub has_more: bool,
}

#[derive(Debug, Clone, Default)]
pub struct TaskRow {
    pub cli_title: Option<String>,
    pub cli_title_source: Option<String>,
    pub cli_created_at: Option<i64>,
    pub cli_updated_at: Option<i64>,
    pub cli_last_outcome: Option<String>,
    pub workspace_key: String,
    pub workspace_path: String,
    pub workspace_identity: Option<String>,
    pub task_id: String,
    pub title: String,
    pub provider: Option<String>,
    pub mode: String,
    pub model: Option<String>,
    pub migration_source: Option<String>,
    pub forked_from_task_id: Option<String>,
    pub cron_automation_id: Option<String>,
    pub off_peak_task_id: Option<String>,
    pub unread_at: Option<i64>,
    pub title_overridden: i64,
    pub searchable_text: String,
    pub meta_json: String,
}

const SELECT_COLS: &str = "workspace_key, workspace_path, workspace_identity, task_id, title, provider, mode, model, migration_source, forked_from_task_id, cron_automation_id, off_peak_task_id, unread_at, title_overridden, searchable_text, meta_json, cli_title, cli_title_source, cli_created_at, cli_updated_at, cli_last_outcome";

fn map_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<TaskRow> {
    Ok(TaskRow {
        workspace_key: r.get(0)?,
        workspace_path: r.get(1)?,
        workspace_identity: r.get(2)?,
        task_id: r.get(3)?,
        title: r.get(4)?,
        provider: r.get(5)?,
        mode: r.get(6)?,
        model: r.get(7)?,
        migration_source: r.get(8)?,
        forked_from_task_id: r.get(9)?,
        cron_automation_id: r.get(10)?,
        off_peak_task_id: r.get(11)?,
        unread_at: r.get(12)?,
        title_overridden: r.get(13)?,
        searchable_text: r.get(14)?,
        meta_json: r.get(15)?,
        cli_title: r.get(16)?,
        cli_title_source: r.get(17)?,
        cli_created_at: r.get(18)?,
        cli_updated_at: r.get(19)?,
        cli_last_outcome: r.get(20)?,
    })
}

fn row_identity(row: &TaskRow) -> Option<String> {
    let column = row.workspace_identity.as_deref().map(js_trim);
    if column == Some(row.workspace_key.as_str()) {
        return column.map(String::from);
    }
    // workspace_key is the real isolation key: a remote-format key wins over a stale identity column.
    if is_remote_workspace_identity(&row.workspace_key) {
        return Some(row.workspace_key.clone());
    }
    None
}

// ---- zcodeTaskMetaSchema (top-level shape; nested objects are accepted as objects) ----
const MODES: [&str; 12] = ["default", "yolo", "guarded", "plan", "edit", "acceptEdits", "auto", "dontAsk", "bypassPermissions", "autoEdit", "build", "twop"];
fn nonempty(v: &Value) -> bool {
    v.as_str().is_some_and(|s| !s.is_empty())
}
fn nonneg_int(v: &Value) -> bool {
    match v {
        Value::Number(n) => n.as_u64().is_some() || n.as_f64().is_some_and(|f| f >= 0.0 && f.fract() == 0.0 && f < 9.007_199_254_740_992e15),
        _ => false,
    }
}
fn is_obj(v: &Value) -> bool {
    v.is_object()
}
/// Returns the stripped, normalised meta or None when the schema rejects it.
fn parse_meta(raw: &str) -> Option<TaskMeta> {
    let Value::Object(m) = serde_json::from_str::<Value>(raw).ok()? else { return None };
    let req = |k: &str, f: fn(&Value) -> bool| m.get(k).is_some_and(f);
    if !(req("taskId", nonempty) && req("traceId", nonempty) && m.get("title").is_some_and(Value::is_string) && req("workspacePath", nonempty) && req("createdAt", nonneg_int) && req("updatedAt", nonneg_int)) {
        return None;
    }
    if !m.get("mode").and_then(Value::as_str).is_some_and(|s| MODES.contains(&s)) {
        return None;
    }
    let mut out = TaskMeta::new();
    for k in ["taskId", "traceId", "title", "workspacePath", "createdAt", "updatedAt", "mode"] {
        out.insert(k.into(), m[k].clone());
    }
    type Check = fn(&Value) -> bool;
    let opt: [(&str, Check); 13] = [
        ("titleOverridden", |v| v.is_boolean()),
        ("workspaceIdentity", nonempty),
        ("workspacePurpose", |v| matches!(v.as_str(), Some("project" | "conversation"))),
        ("model", |v| v.is_string()),
        ("thoughtLevel", nonempty),
        ("runtimeEpoch", nonneg_int),
        ("migrationSource", |v| v.as_str() == Some("claudeCode")),
        ("forkedFromTaskId", nonempty),
        ("cronAutomationId", nonempty),
        ("offPeakTaskId", nonempty),
        ("unreadAt", nonneg_int),
        ("status", |v| matches!(v.as_str(), Some("running" | "completed" | "error"))),
        ("repairState", is_obj),
    ];
    for (k, check) in opt {
        if let Some(v) = m.get(k) {
            if !check(v) {
                return None;
            }
            out.insert(k.into(), v.clone());
        }
    }
    if let Some(v) = m.get("provider") {
        if !matches!(v.as_str(), Some("claude" | "opencode" | "gemini" | "codex" | "glm")) {
            return None;
        }
        out.insert("provider".into(), Value::String("glm".into()));
    }
    if let Some(v) = m.get("lastError") {
        if !(is_obj(v) && v.get("message").is_some_and(nonempty)) {
            return None;
        }
        out.insert("lastError".into(), v.clone());
    }
    if let Some(v) = m.get("changeSummary") {
        if !is_obj(v) {
            return None;
        }
        out.insert("changeSummary".into(), v.clone());
    }
    if let Some(v) = m.get("target") {
        if !(v.is_null() || is_obj(v)) {
            return None;
        }
        out.insert("target".into(), v.clone());
    }
    Some(out)
}

fn put_opt(m: &mut TaskMeta, k: &str, v: Option<Value>) {
    match v {
        Some(v) => {
            m.insert(k.into(), v);
        }
        None => {
            m.remove(k);
        }
    }
}
fn s(v: &Option<String>) -> Option<Value> {
    v.as_ref().map(|x| Value::String(x.clone()))
}

pub fn read_presentation(row: &TaskRow) -> TaskMeta {
    let identity = row_identity(row);
    if let Some(mut meta) = parse_meta(&row.meta_json) {
        meta.insert("taskId".into(), row.task_id.clone().into());
        meta.insert("workspacePath".into(), row.workspace_path.clone().into());
        put_opt(&mut meta, "workspaceIdentity", identity.map(Value::String));
        put_opt(&mut meta, "unreadAt", row.unread_at.map(Value::from));
        // meta_json wins for cron/off-peak; the indexed column is only a fallback.
        let cron = meta.get("cronAutomationId").cloned().or_else(|| s(&row.cron_automation_id));
        put_opt(&mut meta, "cronAutomationId", cron);
        let off = meta.get("offPeakTaskId").cloned().or_else(|| s(&row.off_peak_task_id));
        put_opt(&mut meta, "offPeakTaskId", off);
        meta.insert("titleOverridden".into(), Value::Bool(row.title_overridden == 1));
        return meta;
    }
    let mut m = TaskMeta::new();
    m.insert("taskId".into(), row.task_id.clone().into());
    m.insert("traceId".into(), format!("zcode-{}", row.task_id).into());
    m.insert("title".into(), "".into());
    m.insert("titleOverridden".into(), Value::Bool(row.title_overridden == 1));
    m.insert("workspacePath".into(), row.workspace_path.clone().into());
    put_opt(&mut m, "workspaceIdentity", identity.map(Value::String));
    m.insert("createdAt".into(), 0.into());
    m.insert("updatedAt".into(), 0.into());
    m.insert("mode".into(), row.mode.clone().into());
    put_opt(&mut m, "model", s(&row.model));
    if row.provider.as_deref().is_some_and(|p| !p.is_empty()) {
        m.insert("provider".into(), "glm".into());
    }
    put_opt(&mut m, "migrationSource", s(&row.migration_source));
    put_opt(&mut m, "forkedFromTaskId", s(&row.forked_from_task_id));
    put_opt(&mut m, "cronAutomationId", s(&row.cron_automation_id));
    put_opt(&mut m, "offPeakTaskId", s(&row.off_peak_task_id));
    put_opt(&mut m, "unreadAt", row.unread_at.map(Value::from));
    m
}

/// `rowToMeta`: CLI facts (title/time/outcome) always come from the cli_* columns.
pub fn row_to_meta(row: &TaskRow) -> TaskMeta {
    let mut m = read_presentation(row);
    let title = if row.title_overridden == 1 { row.title.clone() } else { row.cli_title.clone().unwrap_or_default() };
    m.insert("title".into(), title.into());
    m.insert("titleOverridden".into(), Value::Bool(row.title_overridden == 1 || row.cli_title_source.as_deref() == Some("custom")));
    m.insert("createdAt".into(), row.cli_created_at.unwrap_or(0).into());
    m.insert("updatedAt".into(), row.cli_updated_at.unwrap_or(0).into());
    let status = match row.cli_last_outcome.as_deref() {
        Some("interrupted") => Some("completed".to_string()),
        other => other.map(String::from),
    };
    put_opt(&mut m, "status", status.map(Value::String));
    m
}

// ---- search snippets (UTF-16 unit arithmetic, as JS indexOf/slice) ----
const PREFIX: usize = 20;
const SUFFIX: usize = 72;
const MAX_CHARS: usize = 140;
const SNIPPET_LIMIT: usize = 4;

fn is_js_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{FEFF}'
}
fn normalize_snippet(text: &str) -> String {
    // replace(/\s+/g," ").trim().slice(0,140)
    let mut collapsed = String::new();
    let mut in_ws = false;
    for c in text.chars() {
        if is_js_space(c) {
            if !in_ws {
                collapsed.push(' ');
            }
            in_ws = true;
        } else {
            collapsed.push(c);
            in_ws = false;
        }
    }
    let t = js_trim(&collapsed);
    let units: Vec<u16> = t.encode_utf16().take(MAX_CHARS).collect();
    String::from_utf16_lossy(&units)
}
fn find_units(hay: &[u16], needle: &[u16], from: usize) -> Option<usize> {
    if needle.is_empty() {
        return Some(from.min(hay.len()));
    }
    if needle.len() > hay.len() {
        return None;
    }
    (from..=hay.len() - needle.len()).find(|&i| hay[i..i + needle.len()] == *needle)
}
pub fn build_search_snippets(searchable_text: &str, search: Option<&str>) -> Vec<String> {
    let Some(search) = search else { return vec![] };
    if js_trim(searchable_text).is_empty() {
        return vec![];
    }
    let text: Vec<u16> = searchable_text.encode_utf16().collect();
    let norm_search: Vec<u16> = search.to_lowercase().encode_utf16().collect();
    let norm_text: Vec<u16> = searchable_text.to_lowercase().encode_utf16().collect();
    let mut snippets: Vec<String> = vec![];
    let mut ranges: Vec<(usize, usize)> = vec![];
    let mut start_at = 0usize;
    while snippets.len() < SNIPPET_LIMIT && start_at < norm_text.len() {
        let Some(m) = find_units(&norm_text, &norm_search, start_at) else { break };
        let start = m.saturating_sub(PREFIX);
        let end = (m + norm_search.len() + SUFFIX).min(text.len());
        let start = start.min(text.len());
        let prefix = if start > 0 { "..." } else { "" };
        let suffix = if end < text.len() { "..." } else { "" };
        let body = String::from_utf16_lossy(&text[start..end.max(start)]);
        let snippet = normalize_snippet(&format!("{prefix}{body}{suffix}"));
        let overlaps = ranges.iter().any(|&(rs, re)| (re.min(end) as i64 - rs.max(start) as i64) > 0);
        if !snippet.is_empty() && !overlaps {
            snippets.push(snippet);
            ranges.push((start, end));
        }
        start_at = m + norm_search.len();
    }
    if snippets.is_empty() {
        let fallback = normalize_snippet(searchable_text);
        return if fallback.is_empty() { vec![] } else { vec![fallback] };
    }
    snippets
}

fn row_to_item(row: &TaskRow, search: Option<&str>) -> TaskMeta {
    let mut meta = row_to_meta(row);
    let snippets = build_search_snippets(&row.searchable_text, search);
    if let Some(first) = snippets.first() {
        meta.insert("searchSnippet".into(), first.clone().into());
        meta.insert("searchSnippets".into(), snippets.into());
    }
    meta
}

fn normalize_limit(l: Option<f64>) -> Option<i64> {
    l.filter(|v| v.is_finite() && *v > 0.0).map(|v| v.floor() as i64)
}

pub fn query_task_list(db: &Connection, q: &TaskListQuery) -> Result<TaskListResult> {
    let mut keys: Vec<String> = q
        .workspace_scopes
        .iter()
        .map(|sc| resolve_workspace_key(&sc.workspace_path, sc.workspace_identity.as_deref()))
        .filter(|k| !js_trim(k).is_empty())
        .collect();
    keys.sort();
    keys.dedup();
    if keys.is_empty() {
        return Ok(TaskListResult { items: vec![], total: 0, has_more: false });
    }
    let search = q.search.as_deref().map(js_trim).filter(|x| !x.is_empty());
    let like = search.map(|x| format!("%{}%", x.to_lowercase()));
    let mut wh: Vec<String> = vec![
        "deleted = 0".into(),
        "coalesce(cli_deleted,0) = 0".into(),
        "cli_created_at IS NOT NULL".into(),
        format!("workspace_key IN ({})", keys.iter().map(|_| "?").collect::<Vec<_>>().join(", ")),
    ];
    let mut args: Vec<Sql> = keys.into_iter().map(Sql::Text).collect();
    if let Some(p) = &q.provider {
        wh.push("provider = ?".into());
        args.push(Sql::Text(p.clone()));
    }
    match q.kind {
        ListKind::Pinned => wh.push("pinned = 1 AND archived = 0".into()),
        ListKind::Archived => wh.push("archived = 1".into()),
        _ => wh.push("pinned = 0 AND archived = 0".into()),
    }
    if let Some(l) = &like {
        wh.push("(LOWER(CASE WHEN title_overridden=1 THEN title ELSE cli_title END) LIKE ? OR LOWER(searchable_text) LIKE ?)".into());
        args.push(Sql::Text(l.clone()));
        args.push(Sql::Text(l.clone()));
    }
    let where_clause = wh.join(" AND ");
    let total: i64 = db.query_row(&format!("SELECT COUNT(1) AS total FROM tasks WHERE {where_clause}"), params_from_iter(args.iter()), |r| r.get(0))?;
    let limit = normalize_limit(q.limit);
    let mut list_args = args.clone();
    if let Some(l) = limit {
        list_args.push(Sql::Integer(l));
    }
    let order = match q.sort_by {
        SortBy::Created => "cli_created_at DESC, cli_updated_at DESC, task_id DESC",
        SortBy::Updated => "cli_updated_at DESC, cli_created_at DESC, task_id DESC",
    };
    let sql = format!("SELECT {SELECT_COLS} FROM tasks WHERE {where_clause} ORDER BY {order}{}", if limit.is_some() { " LIMIT ?" } else { "" });
    let rows: Vec<TaskRow> = db.prepare(&sql)?.query_map(params_from_iter(list_args.iter()), map_row)?.collect::<std::result::Result<_, _>>()?;
    let purpose: std::collections::HashMap<String, &String> = q
        .workspace_scopes
        .iter()
        .filter_map(|sc| sc.workspace_purpose.as_ref().map(|p| (resolve_workspace_key(&sc.workspace_path, sc.workspace_identity.as_deref()), p)))
        .collect();
    let items: Vec<TaskMeta> = rows
        .iter()
        .map(|row| {
            let mut item = row_to_item(row, search);
            if let Some(p) = purpose.get(&row.workspace_key) {
                item.insert("workspacePurpose".into(), (*p).clone().into());
            }
            item
        })
        .collect();
    let has_more = total > items.len() as i64;
    Ok(TaskListResult { items, total, has_more })
}

#[derive(Debug, Clone, Default)]
pub struct ListMetasParams {
    pub workspace_path: Option<String>,
    pub workspace_identity: Option<String>,
    pub provider: Option<String>,
    pub pinned: Option<bool>,
    pub archived: Option<bool>,
    pub include_deleted: bool,
}
pub fn list_task_metas(db: &Connection, p: &ListMetasParams) -> Result<Vec<TaskMeta>> {
    let wk = p.workspace_path.as_ref().map(|path| resolve_workspace_key(path, p.workspace_identity.as_deref()));
    let sql = format!(
        "SELECT {SELECT_COLS} FROM tasks WHERE (?1 IS NULL OR workspace_key = ?1) AND cli_created_at IS NOT NULL AND (?2 = 1 OR (deleted = 0 AND coalesce(cli_deleted,0) = 0)) AND (?3 IS NULL OR provider = ?3) AND (?4 IS NULL OR pinned = ?4) AND (?5 IS NULL OR archived = ?5) ORDER BY cli_updated_at DESC, cli_created_at DESC, task_id DESC"
    );
    let rows: Vec<TaskRow> = db
        .prepare(&sql)?
        .query_map(
            rusqlite::params![wk, i64::from(p.include_deleted), p.provider, p.pinned.map(i64::from), p.archived.map(i64::from)],
            map_row,
        )?
        .collect::<std::result::Result<_, _>>()?;
    Ok(rows.iter().map(row_to_meta).collect())
}

/// Delete tombstones of a workspace (a deleted task must not reappear after a cold start).
pub fn list_deleted_task_ids(db: &Connection, workspace_path: &str, workspace_identity: Option<&str>, provider: Option<&str>) -> Result<Vec<String>> {
    let wk = resolve_workspace_key(workspace_path, workspace_identity);
    let v = db
        .prepare("SELECT task_id FROM tasks WHERE workspace_key = ?1 AND deleted = 1 AND (?2 IS NULL OR provider = ?2) ORDER BY task_id")?
        .query_map(rusqlite::params![wk, provider], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    Ok(v)
}

pub fn get_task_meta(db: &Connection, workspace_path: &str, workspace_identity: Option<&str>, task_id: &str) -> Result<Option<TaskMeta>> {
    let wk = resolve_workspace_key(workspace_path, workspace_identity);
    let sql = format!("SELECT {SELECT_COLS}, deleted FROM tasks WHERE workspace_key = ?1 AND task_id = ?2");
    let mut st = db.prepare(&sql)?;
    let mut rows = st.query(rusqlite::params![wk, task_id])?;
    let Some(r) = rows.next()? else { return Ok(None) };
    let row = map_row(r)?;
    let deleted: i64 = r.get(21)?;
    Ok(if deleted == 1 { None } else { Some(row_to_meta(&row)) })
}
