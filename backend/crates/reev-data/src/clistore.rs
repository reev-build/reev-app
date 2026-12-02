//! Read-only access to the CLI session store (`db.sqlite`). The Rust host never writes it:
//! only the read halves of sessions.ts, todos.ts, local-settings.ts, input-history.ts and usage.ts
//! are ported. Pass a connection from `db::open_cli_store_read_only`.
use crate::error::Result;
use rusqlite::{params_from_iter, types::Value as Sql, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

/// Known session task types. Unknown values in a filter are dropped.
pub const SESSION_TASK_TYPES: [&str; 7] = ["interactive", "fork", "selection_side_chat", "workflow_parent", "workflow_child", "subagent_child", "nested_workflow_child"];
/// Known title sources.
pub const SESSION_TITLE_SOURCES: [&str; 4] = ["default", "first_input", "generated", "custom"];
/// Valid collaboration modes for a project's stored permission mode.
pub const COLLABORATION_MODES: [&str; 6] = ["plan", "build", "edit", "yolo", "guarded", "auto"];

fn opt_json(s: Option<String>) -> Option<Value> {
    // decodeJson: empty string / null -> undefined; invalid JSON throws in TS
    s.filter(|s| !s.is_empty()).map(|s| serde_json::from_str(&s).unwrap_or(Value::Null))
}
fn put<T: Into<Value>>(m: &mut Map<String, Value>, k: &str, v: Option<T>) {
    if let Some(v) = v {
        m.insert(k.into(), v.into());
    }
}
fn nonempty(s: Option<String>) -> Option<String> {
    s.filter(|s| !s.is_empty())
}

/// decodeSessionRow -> SessionInfo JSON (undefined fields are absent).
fn session_row(r: &Row) -> rusqlite::Result<Value> {
    let g = |n: &str| -> rusqlite::Result<Option<String>> { r.get(n) };
    let gi = |n: &str| -> rusqlite::Result<Option<i64>> { r.get(n) };
    let mut m = Map::new();
    m.insert("id".into(), json!(r.get::<_, String>("id")?));
    m.insert("projectID".into(), json!(r.get::<_, String>("project_id")?));
    put(&mut m, "workspaceID", nonempty(g("workspace_id")?));
    put(&mut m, "parentID", nonempty(g("parent_id")?));
    put(&mut m, "traceID", nonempty(g("trace_id")?));
    let tt = g("task_type")?.filter(|t| SESSION_TASK_TYPES.contains(&t.as_str())).unwrap_or_else(|| "interactive".into());
    m.insert("taskType".into(), json!(tt));
    m.insert("slug".into(), json!(r.get::<_, String>("slug")?));
    m.insert("directory".into(), json!(r.get::<_, String>("directory")?));
    put(&mut m, "path", g("path")?);
    m.insert("title".into(), json!(r.get::<_, String>("title")?));
    put(&mut m, "lastOutcome", g("last_outcome")?);
    let ts = g("title_source")?.filter(|t| SESSION_TITLE_SOURCES.contains(&t.as_str())).unwrap_or_else(|| "first_input".into());
    m.insert("titleSource".into(), json!(ts));
    put(&mut m, "titleMessageID", nonempty(g("title_message_id")?));
    m.insert("version".into(), json!(r.get::<_, String>("version")?));
    put(&mut m, "shareURL", g("share_url")?);
    put(&mut m, "summaryAdditions", gi("summary_additions")?);
    put(&mut m, "summaryDeletions", gi("summary_deletions")?);
    put(&mut m, "summaryFiles", gi("summary_files")?);
    put(&mut m, "summaryDiffs", opt_json(g("summary_diffs")?));
    put(&mut m, "revert", opt_json(g("revert")?));
    put(&mut m, "permission", opt_json(g("permission")?));
    let mut t = Map::new();
    t.insert("created".into(), json!(r.get::<_, i64>("time_created")?));
    t.insert("updated".into(), json!(r.get::<_, i64>("time_updated")?));
    put(&mut t, "titleUpdated", gi("time_title_updated")?);
    put(&mut t, "compacting", gi("time_compacting")?);
    put(&mut t, "deleted", gi("time_deleted")?);
    m.insert("time".into(), Value::Object(t));
    Ok(Value::Object(m))
}

/// Read one session by id, as a JSON object. `None` when absent.
pub fn get_session(db: &Connection, session_id: &str) -> Result<Option<Value>> {
    Ok(db.query_row("select * from session where id = ?", [session_id], session_row).optional()?)
}

/// Filters for [`list_sessions`]. Empty `project_id` and `directory` are ignored (JS truthiness).
#[derive(Debug, Clone, Default)]
pub struct ListSessionsInput {
    /// Only sessions of this project.
    pub project_id: Option<String>,
    /// None = unconstrained; Some(None) = `workspace_id is null`; Some(Some(x)) = equality.
    pub workspace_id: Option<Option<String>>,
    /// Exact directory match.
    pub directory: Option<String>,
    /// Path filter: matches the path itself or anything beneath it. An empty path matches sessions with no path.
    pub path: Option<String>,
    /// Only root sessions (no parent).
    pub roots: bool,
    /// Keep only these task types (known ones, deduplicated).
    pub task_types: Vec<String>,
    /// Maximum rows; `None` is unlimited.
    pub limit: Option<i64>,
}

/// List non-deleted sessions matching the filters, newest update first (`time_updated desc, id desc`).
pub fn list_sessions(db: &Connection, input: &ListSessionsInput) -> Result<Vec<Value>> {
    let mut clauses: Vec<String> = vec!["time_deleted is null".into()];
    let mut values: Vec<Sql> = vec![];
    // JS truthiness: empty string is falsy for projectID/directory.
    if let Some(p) = input.project_id.as_ref().filter(|s| !s.is_empty()) {
        clauses.push("project_id = ?".into());
        values.push(Sql::Text(p.clone()));
    }
    match &input.workspace_id {
        Some(None) => clauses.push("workspace_id is null".into()),
        Some(Some(w)) => {
            clauses.push("workspace_id = ?".into());
            values.push(Sql::Text(w.clone()));
        }
        None => {}
    }
    if let Some(d) = input.directory.as_ref().filter(|s| !s.is_empty()) {
        clauses.push("directory = ?".into());
        values.push(Sql::Text(d.clone()));
    }
    if let Some(p) = &input.path {
        if p.is_empty() {
            clauses.push("(path is null or path = '')".into());
        } else {
            clauses.push("(path = ? or path like ?)".into());
            values.push(Sql::Text(p.clone()));
            values.push(Sql::Text(format!("{p}/%")));
        }
    }
    if input.roots {
        clauses.push("parent_id is null".into());
    }
    // normalizeSessionTaskTypes: keep known types, dedupe, preserve order
    let mut tts: Vec<&str> = vec![];
    for t in &input.task_types {
        if SESSION_TASK_TYPES.contains(&t.as_str()) && !tts.contains(&t.as_str()) {
            tts.push(t);
        }
    }
    if !tts.is_empty() {
        clauses.push(format!("task_type in ({})", tts.iter().map(|_| "?").collect::<Vec<_>>().join(", ")));
        values.extend(tts.iter().map(|t| Sql::Text((*t).into())));
    }
    let limit = match input.limit {
        Some(l) if l > 0 => {
            values.push(Sql::Integer(l));
            " limit ?"
        }
        _ => "",
    };
    let sql = format!("select * from session where {} order by time_updated desc, id desc{}", clauses.join(" and "), limit);
    let mut st = db.prepare(&sql)?;
    let rows = st.query_map(params_from_iter(values.iter()), session_row)?.collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// One todo row of a session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TodoItem {
    /// Todo text.
    pub content: String,
    /// Status string as stored by the CLI.
    pub status: String,
    /// Priority string as stored by the CLI.
    pub priority: String,
}
/// Todos of a session in stored position order.
pub fn read_todos(db: &Connection, session_id: &str) -> Result<Vec<TodoItem>> {
    let rows = db
        .prepare("select content,status,priority from todo where session_id = ? order by position asc")?
        .query_map([session_id], |r| Ok(TodoItem { content: r.get(0)?, status: r.get(1)?, priority: r.get(2)? }))?
        .collect::<std::result::Result<_, _>>()?;
    Ok(rows)
}

fn read_local_setting(db: &Connection, scope: &str, scope_id: &str, ns: &str, key: &str) -> Result<Option<String>> {
    Ok(db.query_row("select value from local_setting where scope = ? and scope_id = ? and namespace = ? and key = ?", [scope, scope_id, ns, key], |r| r.get(0)).optional()?)
}
/// getProjectPermission: local_setting first, legacy `permission` table second. None when absent.
pub fn get_project_permission(db: &Connection, project_id: &str) -> Result<Option<Value>> {
    if let Some(v) = read_local_setting(db, "project", project_id, "permission", "ruleset")? {
        return Ok(opt_json(Some(v)));
    }
    let row: Option<String> = db.query_row("select data from permission where project_id = ?", [project_id], |r| r.get(0)).optional()?;
    Ok(opt_json(row))
}
/// Stored collaboration mode for a project. `None` when unset, unparsable or not in [`COLLABORATION_MODES`].
pub fn get_project_permission_mode(db: &Connection, project_id: &str) -> Result<Option<String>> {
    let Some(v) = read_local_setting(db, "project", project_id, "permission", "mode")? else { return Ok(None) };
    let parsed = opt_json(Some(v));
    Ok(parsed.and_then(|p| p.get("mode").and_then(|m| m.as_str().map(String::from))).filter(|m| COLLABORATION_MODES.contains(&m.as_str())))
}

/// Attachment stored with an input history entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputHistoryAttachment {
    /// One of `file`, `image`, `pdf`, `url`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Attachment path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Inline content (never a `data:` URL after normalization).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
}
/// One recalled prompt from a project's input history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InputHistoryEntry {
    /// Entry id.
    pub id: String,
    /// Project id.
    #[serde(rename = "projectID")]
    pub project_id: String,
    /// Session id; omitted when empty.
    #[serde(rename = "sessionID", skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    /// Prompt text.
    pub text: String,
    /// Normalized attachments; omitted when none survive.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<InputHistoryAttachment>>,
    /// Entry kind as stored.
    pub kind: String,
    /// Timestamps.
    pub time: InputHistoryTime,
}
/// Timestamps of an input history entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InputHistoryTime {
    /// Creation time, epoch milliseconds.
    pub created: i64,
}

fn js_trim(s: &str) -> &str {
    crate::identity::js_trim(s)
}
/// normalizedInputHistoryAttachments
pub fn normalize_attachments(a: Option<Vec<InputHistoryAttachment>>) -> Option<Vec<InputHistoryAttachment>> {
    let out: Vec<_> = a
        .unwrap_or_default()
        .into_iter()
        .filter_map(|x| {
            if !["file", "image", "pdf", "url"].contains(&x.kind.as_str()) {
                return None;
            }
            let path = x.path.as_deref().map(js_trim).filter(|s| !s.is_empty()).map(String::from);
            let content = x.content.as_deref().map(js_trim).filter(|s| !s.is_empty() && !s.starts_with("data:")).map(String::from);
            if path.is_none() && content.is_none() {
                return None;
            }
            Some(InputHistoryAttachment { kind: x.kind, path, content })
        })
        .collect();
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// recallPreviousInputHistory (newest first; `skip` = offset). Read-only.
pub fn recall_previous_input_history(db: &Connection, project_id: &str, skip: i64) -> Result<Option<InputHistoryEntry>> {
    Ok(db
        .query_row("select id,project_id,session_id,text,attachments,kind,time_created from input_history where project_id = ? order by time_created desc, id desc limit 1 offset ?", rusqlite::params![project_id, skip], |r| {
            let att: Option<String> = r.get(4)?;
            let parsed: Option<Vec<InputHistoryAttachment>> = att.filter(|s| !s.is_empty()).and_then(|s| serde_json::from_str(&s).ok());
            let sid: Option<String> = r.get(2)?;
            Ok(InputHistoryEntry { id: r.get(0)?, project_id: r.get(1)?, session_id: sid.filter(|s| !s.is_empty()), text: r.get(3)?, attachments: normalize_attachments(parsed), kind: r.get(5)?, time: InputHistoryTime { created: r.get(6)? } })
        })
        .optional()?)
}

// ---- usage ----
/// Aggregated usage for the app over a time window, as JSON values shaped like the TS result.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUsage {
    /// Overall totals.
    pub totals: Value,
    /// Per-turn totals.
    pub turn_totals: Value,
    /// Per-tool totals.
    pub tool_totals: Value,
    /// Usage per model.
    pub models: Vec<Value>,
    /// Usage per tool.
    pub tools: Vec<Value>,
    /// Usage per day, using the supplied timezone offset.
    pub days: Vec<Value>,
    /// Usage per day and model.
    pub day_models: Vec<Value>,
}

fn num(v: Option<f64>) -> Value {
    match v {
        None => Value::Null,
        Some(f) if f.fract() == 0.0 && f.abs() < 9e15 => json!(f as i64),
        Some(f) => json!(f),
    }
}

/// queryAppUsage. Day buckets use a fixed offset: dayIndex = floor((started_at + off)/DAY) (SQLite integer division).
pub fn query_app_usage(db: &Connection, since: i64, until: i64, tz_offset_ms: i64) -> Result<AppUsage> {
    const DAY_MS: i64 = 86_400_000;
    let totals = db.query_row(
        "select coalesce(sum(computed_total_tokens), 0), coalesce(sum(input_tokens), 0), coalesce(sum(output_tokens), 0), coalesce(sum(reasoning_tokens), 0), coalesce(sum(cache_creation_input_tokens), 0), coalesce(sum(cache_read_input_tokens), 0), count(*), coalesce(sum(case when status = 'error' then 1 else 0 end), 0), avg(time_to_first_token_ms) from model_usage where started_at >= ? and started_at <= ?",
        [since, until],
        |r| {
            Ok(json!({"totalTokens": r.get::<_,i64>(0)?, "inputTokens": r.get::<_,i64>(1)?, "outputTokens": r.get::<_,i64>(2)?, "reasoningTokens": r.get::<_,i64>(3)?, "cacheCreationTokens": r.get::<_,i64>(4)?, "cacheReadTokens": r.get::<_,i64>(5)?, "modelRequestCount": r.get::<_,i64>(6)?, "modelErrorCount": r.get::<_,i64>(7)?, "avgTimeToFirstTokenMs": num(r.get::<_,Option<f64>>(8)?)}))
        },
    )?;
    let (sessions, turns, avg_turn): (i64, i64, Option<f64>) = db.query_row("select count(distinct session_id), count(*), avg(case when status = 'completed' then duration_ms else null end) from turn_usage where started_at >= ? and started_at <= ?", [since, until], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    let longest: i64 = db.query_row("select coalesce(max(sessionDurationMs), 0) from (select coalesce(sum(case when status = 'completed' then duration_ms else 0 end), 0) as sessionDurationMs from turn_usage where started_at >= ? and started_at <= ? group by session_id)", [since, until], |r| r.get(0))?;
    let turn_totals = json!({"totalSessions": sessions, "totalTurns": turns, "avgTurnDurationMs": num(avg_turn), "longestSessionMs": longest});
    let (calls, errs): (i64, i64) = db.query_row("select count(*), coalesce(sum(case when status = 'error' then 1 else 0 end), 0) from tool_usage where started_at >= ? and started_at <= ?", [since, until], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let tool_totals = json!({"toolCallCount": calls, "toolErrorCount": errs});
    let models = db
        .prepare("select model_id, coalesce(sum(computed_total_tokens), 0) as totalTokens, coalesce(sum(input_tokens), 0), coalesce(sum(output_tokens), 0), count(*) from model_usage where started_at >= ? and started_at <= ? group by model_id order by totalTokens desc")?
        .query_map([since, until], |r| Ok(json!({"modelId": r.get::<_,Option<String>>(0)?, "totalTokens": r.get::<_,i64>(1)?, "inputTokens": r.get::<_,i64>(2)?, "outputTokens": r.get::<_,i64>(3)?, "requestCount": r.get::<_,i64>(4)?})))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let tools = db
        .prepare("select tool_name, count(*) as callCount, coalesce(sum(case when status = 'error' then 1 else 0 end), 0), avg(duration_ms) from tool_usage where started_at >= ? and started_at <= ? group by tool_name order by callCount desc")?
        .query_map([since, until], |r| Ok(json!({"toolName": r.get::<_,String>(0)?, "callCount": r.get::<_,i64>(1)?, "errorCount": r.get::<_,i64>(2)?, "avgDurationMs": num(r.get::<_,Option<f64>>(3)?)})))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut day_map: std::collections::BTreeMap<i64, (i64, i64, i64)> = Default::default();
    let q = |sql: &str| -> rusqlite::Result<Vec<(i64, i64)>> { db.prepare(sql)?.query_map([tz_offset_ms, DAY_MS, since, until], |r| Ok((r.get(0)?, r.get(1)?)))?.collect() };
    for (d, t) in q("select cast((started_at + ?) / ? as integer) as dayIndex, coalesce(sum(computed_total_tokens), 0) from model_usage where started_at >= ? and started_at <= ? group by dayIndex")? {
        day_map.entry(d).or_default().0 = t;
    }
    for (d, t) in q("select cast((started_at + ?) / ? as integer) as dayIndex, count(*) from turn_usage where started_at >= ? and started_at <= ? group by dayIndex")? {
        day_map.entry(d).or_default().1 = t;
    }
    for (d, t) in q("select cast((started_at + ?) / ? as integer) as dayIndex, count(*) from tool_usage where started_at >= ? and started_at <= ? group by dayIndex")? {
        day_map.entry(d).or_default().2 = t;
    }
    let days = day_map.into_iter().map(|(d, (t, tu, tc))| json!({"dayIndex": d, "totalTokens": t, "turnCount": tu, "toolCallCount": tc})).collect();
    let day_models = db
        .prepare("select cast((started_at + ?) / ? as integer) as dayIndex, model_id, coalesce(sum(computed_total_tokens), 0) from model_usage where started_at >= ? and started_at <= ? group by dayIndex, model_id")?
        .query_map([tz_offset_ms, DAY_MS, since, until], |r| Ok(json!({"dayIndex": r.get::<_,i64>(0)?, "modelId": r.get::<_,Option<String>>(1)?, "totalTokens": r.get::<_,i64>(2)?})))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(AppUsage { totals, turn_totals, tool_totals, models, tools, days, day_models })
}

fn integer(v: Option<i64>) -> i64 {
    v.unwrap_or(0).max(0)
}
struct StoredUsage {
    input: Option<i64>,
    cache_creation: Option<i64>,
    cache_read: Option<i64>,
    computed_total: Option<i64>,
    output: Option<i64>,
    provider_total: Option<i64>,
}
fn input_side_tokens(r: &StoredUsage) -> i64 {
    let input = integer(r.input);
    let cache = integer(r.cache_creation) + integer(r.cache_read);
    if input <= 0 {
        return cache;
    }
    if cache <= 0 {
        return input;
    }
    let output = integer(r.output);
    let total = integer(r.provider_total.or(r.computed_total));
    if total > 0 {
        let total_input_distance = (total - (input + output)).abs();
        let no_cache_input_distance = (total - (input + cache + output)).abs();
        if no_cache_input_distance < total_input_distance {
            return input + cache;
        }
    }
    input
}
fn baseline_source(q: &str) -> Option<&str> {
    matches!(q, "main_turn" | "subagent" | "workflow_child").then_some(q)
}

/// queryTaskUsage: per-session incremental accounting with compaction-safe input baselines.
pub fn query_task_usage(db: &Connection, session_id: &str) -> Result<Value> {
    struct R {
        usage: StoredUsage,
        query_source: String,
        reasoning: Option<i64>,
        status: String,
    }
    let rows = db
        .prepare("select query_source,status,input_tokens,output_tokens,reasoning_tokens,cache_creation_input_tokens,cache_read_input_tokens,computed_total_tokens,provider_total_tokens from model_usage where session_id = ? order by started_at asc, id asc")?
        .query_map([session_id], |r| {
            Ok(R { query_source: r.get(0)?, status: r.get(1)?, reasoning: r.get(4)?, usage: StoredUsage { input: r.get(2)?, output: r.get(3)?, cache_creation: r.get(5)?, cache_read: r.get(6)?, computed_total: r.get(7)?, provider_total: r.get(8)? } })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let (mut total, mut input, mut output, mut reasoning, mut cc, mut cr, mut errs) = (0i64, 0i64, 0i64, 0i64, 0i64, 0i64, 0i64);
    let mut baselines: std::collections::BTreeMap<String, i64> = Default::default();
    for row in &rows {
        let raw_total = row.usage.provider_total.or(row.usage.computed_total).unwrap_or(0);
        let input_side = input_side_tokens(&row.usage);
        let source = baseline_source(&row.query_source);
        let incremental = match source {
            None => input_side,
            Some(s) => (input_side - baselines.get(s).copied().unwrap_or(0)).max(0),
        };
        if let Some(s) = source {
            baselines.insert(s.to_string(), input_side);
        }
        let non_input = (raw_total - input_side).max(0);
        total += incremental + non_input;
        input += incremental;
        output += row.usage.output.unwrap_or(0);
        reasoning += row.reasoning.unwrap_or(0);
        if source.is_none() {
            cc += row.usage.cache_creation.unwrap_or(0);
            cr += row.usage.cache_read.unwrap_or(0);
        }
        if row.status == "error" {
            errs += 1;
        }
    }
    Ok(json!({"sessionID": session_id, "totalTokens": total, "inputTokens": input, "outputTokens": output, "reasoningTokens": reasoning, "cacheCreationTokens": cc, "cacheReadTokens": cr, "modelRequestCount": rows.len(), "modelErrorCount": errs, "inputBaselineBySource": baselines}))
}

/// v4-bridge `loadStoredSessionSummaries`: cold-start sessions-index seed (SessionSummary wire JSON, camelCase).
/// Remote workspaces filter by workspace identity AND the real path; local ones by path only. The
/// legacy-remote claim step (a store write) is not performed here.
pub fn stored_session_summaries(db: &Connection, workspace_id: &str) -> Result<Vec<Value>> {
    let remote = crate::identity::parse_remote_workspace_identity(workspace_id);
    let directory = remote.as_ref().map(|r| r.workspace_path.clone()).unwrap_or_else(|| workspace_id.to_string());
    let input = ListSessionsInput {
        directory: Some(directory),
        limit: Some(200),
        task_types: vec!["interactive".into(), "fork".into(), "workflow_parent".into()],
        workspace_id: remote.as_ref().map(|_| Some(workspace_id.to_string())),
        ..Default::default()
    };
    let mut out = vec![];
    for s in list_sessions(db, &input)? {
        let outcome = s.get("lastOutcome").and_then(|v| v.as_str());
        let phase = match outcome {
            Some("error") => "error",
            Some("interrupted") => "completedInterrupted",
            _ => "completedSuccess",
        };
        let ts = match s.get("titleSource").and_then(|v| v.as_str()) {
            Some("custom") => "custom",
            Some("default") => "default",
            _ => "generated",
        };
        let mut m = Map::new();
        m.insert("sessionId".into(), s["id"].clone());
        m.insert("workspaceId".into(), json!(workspace_id));
        if let Some(p) = s.get("parentID") {
            m.insert("parentSessionId".into(), p.clone());
        }
        m.insert("title".into(), s["title"].clone());
        m.insert("titleSource".into(), json!(ts));
        m.insert("phase".into(), json!(phase));
        if let Some(o) = outcome {
            m.insert("lastOutcome".into(), json!(o));
        }
        m.insert("sessionEnded".into(), json!(true));
        m.insert("hasBackgroundWork".into(), json!(false));
        m.insert("lastActivityAt".into(), s["time"]["updated"].clone());
        m.insert("createdAt".into(), s["time"]["created"].clone());
        out.push(Value::Object(m));
    }
    Ok(out)
}
