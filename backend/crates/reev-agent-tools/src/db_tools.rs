//! 2P mode database tools (spec §34): the eight Db* tools over the host's DbQueryPort.
//! Reference: apps/zcode-cli db-query.ts. The tools are advertised in every mode - Ahmed's decision,
//! 2026-12-06: they show up normally and throw when he tries to use them outside 2P - and each call
//! re-checks the mode and the connection at call time, naming the real cause and the real fix.

use crate::ports::{DbPortState, DbQueryPort};
use crate::{Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Value};
use std::sync::Arc;

fn mode_gate(ctx: &ToolCtx, tool: &str) -> Result<(), ToolError> {
    let mode = *ctx.session_mode.lock().unwrap_or_else(|e| e.into_inner());
    if mode != reev_agent_core::types::Mode::Twop {
        return Err(ToolError::Failed(format!(
            "{tool} is available only in 2P Mode, ask the user to switch."
        )));
    }
    Ok(())
}

/// The refusal text when the connection is not usable: one sentence per real cause, each ending in
/// the action that fixes it. "not available" alone is the answer that wasted a debugging session.
fn refusal(port: &Arc<dyn DbQueryPort>, tool: &str) -> String {
    match port.state() {
        DbPortState::NoSecret => format!(
            "{tool} cannot reach the 2P database: the profile is saved but its password is missing. \
             Ask the user to re-enter the password in Settings -> Remote Database (2P Mode)."
        ),
        DbPortState::SecretUnreadable(why) => format!(
            "{tool} cannot reach the 2P database: the saved password could not be read ({why}). \
             Ask the user to re-enter the password in Settings -> Remote Database (2P Mode)."
        ),
        DbPortState::PoolDown(why) => format!(
            "{tool} cannot reach the 2P database: the connection the app opened at startup is down \
             ({why}). Ask the user to open Settings -> Remote Database (2P Mode) and run Test, which \
             reopens it."
        ),
        DbPortState::Ready | DbPortState::NotConfigured => format!(
            "{tool} has no 2P database configured: no profile is saved. Ask the user to open \
             Settings -> Remote Database (2P Mode), enter the server host, port, database, login and \
             password, then Test and Save."
        ),
    }
}

fn profile_gate(port: &Arc<dyn DbQueryPort>, tool: &str) -> Result<(), ToolError> {
    if port.available() {
        return Ok(());
    }
    Err(ToolError::Failed(refusal(port, tool)))
}

/// Render a query result for the model: compact rows JSON plus an honest truncation header.
fn render_query(v: &Value) -> String {
    let rows = v["rows"].as_array().map(|r| r.len()).unwrap_or(0);
    let truncated = v["truncated"] == true;
    let mut out = String::new();
    if truncated {
        out.push_str(&format!("TRUNCATED at {rows} rows / 64KB — add a WHERE or TOP and re-run for the rest.\n"));
    }
    out.push_str(&serde_json::to_string_pretty(&json!({"columns": v["columns"], "rows": v["rows"], "rowCount": v["rowCount"], "elapsedMs": v["elapsedMs"]})).unwrap_or_default());
    out
}

pub struct DbQueryTool {
    pub port: Arc<dyn DbQueryPort>,
}

impl Tool for DbQueryTool {
    fn name(&self) -> &str {
        "DbQuery"
    }
    fn description(&self) -> String {
        r#"Execute one read-only SELECT against the remote database configured in Settings (2P Mode) and return capped rows. The connection is read-only, so INSERT/UPDATE/DELETE/DDL are rejected rather than run. Use DbSearch or DbProfile for one person's record and DbStatus for many entities at once; reach for this for everything else, once DbSchema or DbRules has told you the columns."#.to_string()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{"sql":{"type":"string","maxLength":100000,"description":"A single read-only SELECT statement (max 100,000 characters, the reference's cap)"}},"required":["sql"],"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        mode_gate(ctx, "DbQuery")?;
        profile_gate(&self.port, "DbQuery")?;
        let sql = input.get("sql").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
            .ok_or_else(|| ToolError::InvalidInput("sql is required — a read-only SELECT statement".into()))?;
        match self.port.query(sql) {
            Ok(v) => Ok(ToolOutput::ok(render_query(&v)).with_meta(v)),
            Err((code, message)) => Err(ToolError::Failed(format!("{code}: {message}"))),
        }
    }
}

pub struct DbSchemaTool {
    pub port: Arc<dyn DbQueryPort>,
}

impl Tool for DbSchemaTool {
    fn name(&self) -> &str {
        "DbSchema"
    }
    fn description(&self) -> String {
        r#"Explore the remote database schema: tables with their columns, data types, primary keys and nullability. Defaults to scope=business. Call it before writing your first query so you never guess a column name. It reads structure only: no rows (DbQuery), no business rules or golden queries (DbRules)."#.to_string()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{"scope":{"type":"string","enum":["business","all"],"description":"Optional: the scope is passed to the host, which decides what it supports and refuses the rest."}},"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        mode_gate(ctx, "DbSchema")?;
        profile_gate(&self.port, "DbSchema")?;
        let scope = input.get("scope").and_then(Value::as_str);
        match self.port.schema(scope) {
            Ok(v) => {
                let mut text = String::new();
                if v["truncated"] == true {
                    text.push_str("TRUNCATED — the schema listing exceeded 64KB; query information_schema for the tables you need.\n");
                }
                text.push_str(&format!("{} tables\n", v["tableCount"].as_u64().unwrap_or(0)));
                text.push_str(v["schema"].as_str().unwrap_or(""));
                Ok(ToolOutput::ok(text).with_meta(v))
            }
            Err((code, message)) => Err(ToolError::Failed(format!("{code}: {message}"))),
        }
    }
}

/// `camelCase` -> `camel Case` (the reference's humanizeFieldName).
fn humanize_field_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    let chars: Vec<char> = name.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if i > 0 && c.is_ascii_uppercase() && chars[i - 1].is_ascii_lowercase() {
            out.push(' ');
        }
        out.push(*c);
    }
    out
}

fn format_cell_value(v: &Value) -> String {
    match v {
        Value::Null => "—".to_string(),
        Value::Bool(true) => "نعم".to_string(),
        Value::Bool(false) => "لا".to_string(),
        Value::String(s) if s.is_empty() => "—".to_string(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn format_object_parts(obj: Option<&Value>, strip_id_suffix: bool, dates: bool) -> String {
    let Some(map) = obj.and_then(Value::as_object) else { return String::new() };
    map.iter()
        .map(|(k, v)| {
            let key = if strip_id_suffix { k.strip_suffix("Id").unwrap_or(k) } else { k.as_str() };
            let value = if dates {
                v.as_str().map(|s| s.chars().take(10).collect::<String>()).unwrap_or_else(|| format_cell_value(v))
            } else {
                format_cell_value(v)
            };
            format!("{}: {}", humanize_field_name(key), value)
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

fn format_search_row(row: &Value) -> String {
    let display = row["display"].as_str().unwrap_or("");
    let id = row["entityId"].as_i64().unwrap_or(0);
    let badge = row["entityType"].as_str().map(|t| format!(" [{t}]")).unwrap_or_default();
    let parts = [
        format_object_parts(row.get("identifiers"), false, false),
        format_object_parts(row.get("labels"), true, false),
        format_object_parts(row.get("dates"), false, true),
    ]
    .into_iter()
    .filter(|p| !p.is_empty())
    .collect::<Vec<_>>()
    .join(" | ");
    if parts.is_empty() {
        format!("- **{display}** (id: {id}){badge}")
    } else {
        format!("- **{display}** (id: {id}){badge}\n  {parts}")
    }
}

pub struct DbSearchTool {
    pub port: Arc<dyn DbQueryPort>,
}

const ENTITY_TYPES: [&str; 5] = ["recruit", "centerforce", "police", "officer", "temporary"];

impl Tool for DbSearchTool {
    fn name(&self) -> &str {
        "DbSearch"
    }
    fn description(&self) -> String {
        "Search the remote database for a person. Use this FIRST for any question about a specific person \
         (\"is there a recruit named X?\", \"find the record of Y\"). \
         Search is Arabic-normalized on both sides — hamza/alef variants (أ/إ/آ/ا), alef maqsura (ى/ي), \
         ta marbuta (ة/ه), diacritics and tatweel are all matched automatically, and spaces are ignored, \
         so you do NOT need to guess the exact spelling. Also searches ID/police numbers and phone numbers. \
         Returns at most `limit` rows plus the true total. When total > shown, narrow the query instead of \
         listing everyone. Use the returned entityId with DbProfile for the full record."
            .into()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{
            "query":{"type":"string","maxLength":300,"description":"Name fragment (one or more parts), police number, or phone fragment. Arabic spelling variants are handled automatically. Max 300 characters."},
            "limit":{"type":"number","minimum":1,"maximum":50,"description":"Max rows to display (1-50, default 15). The true total is always reported separately."},
            "entityType":{"type":"string","enum":ENTITY_TYPES,"description":"Which entity table to search. Omit to search ALL five entity types (rows are tagged with their type). Use this to avoid cross-type id collisions."}
        },"required":["query"],"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        mode_gate(ctx, "DbSearch")?;
        profile_gate(&self.port, "DbSearch")?;
        if let Some(obj) = input.as_object() {
            for k in obj.keys() {
                if !["query", "limit", "entityType"].contains(&k.as_str()) {
                    return Err(ToolError::InvalidInput(format!("unknown DbSearch argument {k:?}")));
                }
            }
        }
        let query = input.get("query").and_then(Value::as_str).map(str::trim).unwrap_or("");
        if query.is_empty() {
            return Err(ToolError::InvalidInput("query is required — a name, police number, or phone fragment".into()));
        }
        if query.chars().count() > 300 {
            return Err(ToolError::InvalidInput("query too long (max 300 chars)".into()));
        }
        let limit = input.get("limit").and_then(Value::as_i64);
        if let Some(l) = limit {
            if !(1..=50).contains(&l) {
                return Err(ToolError::InvalidInput("limit must be between 1 and 50".into()));
            }
        }
        let entity_type = match input.get("entityType").and_then(Value::as_str) {
            Some(t) if ENTITY_TYPES.contains(&t) => Some(t),
            Some(t) => return Err(ToolError::InvalidInput(format!("unknown entityType {t:?}"))),
            None => None,
        };
        let result = match self.port.search_entities(query, limit, entity_type) {
            Ok(v) => v,
            Err((code, message)) => return Err(ToolError::Failed(format!("{code}: {message}"))),
        };
        let total = result["total"].as_i64().unwrap_or(0);
        let shown = result["shown"].as_i64().unwrap_or(0);
        let elapsed = result["elapsedMs"].as_u64().unwrap_or(0);
        if total == 0 {
            let cols = result["searchedColumns"]
                .as_array()
                .map(|c| c.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(", "))
                .unwrap_or_default();
            let text = format!(
                "No matches for \"{query}\" in {cols} ({elapsed}ms).\n\
                 Search is Arabic-normalized on both sides (أ/إ/آ→ا, ى→ي, ة→ه, diacritics removed, spaces ignored), so spelling variants are already covered.\n\
                 If the person should exist, try a shorter fragment (e.g. one name part) or the police number."
            );
            return Ok(ToolOutput::ok(text).with_meta(result));
        }
        let header = if result["truncated"] == true {
            format!("Found {total} match(es) — showing first {shown}. Narrow the query (more name parts or the police number) to reach a specific person.")
        } else {
            format!("Found {total} match(es) — showing all {shown}.")
        };
        let rows = result["rows"].as_array().cloned().unwrap_or_default();
        let mut lines = vec![header, String::new()];
        lines.extend(rows.iter().map(format_search_row));
        lines.push(String::new());
        lines.push("Next: call DbProfile with the entityId **and entityType** above for the full record (state, custody, medical, detentions, departures).".to_string());
        Ok(ToolOutput::ok(lines.join("\n")).with_meta(result))
    }
}

pub struct DbProfileTool {
    pub port: Arc<dyn DbQueryPort>,
}

impl Tool for DbProfileTool {
    fn name(&self) -> &str {
        "DbProfile"
    }
    fn description(&self) -> String {
        "Read the complete record of one person identified by the entityId that DbSearch returned. \
         This single call returns the main row (with reference labels such as governorate/unit/qualification) \
         AND every related history table (state changes, custody, medical, detentions, return orders) \
         in one shot — do NOT hand-write joins for this. \
         IMPORTANT: current state must be read from the OPEN history row (EndDate is null), because the stored \
         state column on the main row can be stale; the tool flags which source it used. \
         Prefer this over DbQuery for 'tell me about person X' questions."
            .into()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{
            "entityId":{"type":"number","description":"The entityId returned by DbSearch for this person."},
            "entityType":{"type":"string","enum":ENTITY_TYPES,"description":"The entity type of this id. Strongly recommended: ids collide across tables (Id=1 exists in all five). Without it the server auto-detects, which can return a different person."}
        },"required":["entityId"],"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        mode_gate(ctx, "DbProfile")?;
        profile_gate(&self.port, "DbProfile")?;
        if let Some(obj) = input.as_object() {
            for k in obj.keys() {
                if !["entityId", "entityType"].contains(&k.as_str()) {
                    return Err(ToolError::InvalidInput(format!("unknown DbProfile argument {k:?}")));
                }
            }
        }
        let entity_id = input.get("entityId").and_then(Value::as_i64).filter(|id| *id > 0)
            .ok_or_else(|| ToolError::InvalidInput("entityId must be a positive integer returned by DbSearch".into()))?;
        let entity_type = match input.get("entityType").and_then(Value::as_str) {
            Some(t) if ENTITY_TYPES.contains(&t) => Some(t),
            Some(t) => return Err(ToolError::InvalidInput(format!("unknown entityType {t:?}"))),
            None => None,
        };
        let profile = match self.port.read_entity_profile(entity_id, entity_type) {
            Ok(v) => v,
            Err((code, message)) => return Err(ToolError::Failed(format!("{code}: {message}"))),
        };
        let display = profile["display"].as_str().unwrap_or("");
        let elapsed = profile["elapsedMs"].as_u64().unwrap_or(0);
        let labels = profile.get("labels");
        let mut lines = vec![format!("# {display} (id: {entity_id}) — {elapsed}ms"), String::new(), "## Fields".to_string()];
        if let Some(fields) = profile["fields"].as_object() {
            for (key, value) in fields {
                let label = labels.and_then(|l| l.get(key)).and_then(Value::as_str);
                let shown = match label {
                    Some(l) if !l.is_empty() => format!("{} — {}", format_cell_value(value), l),
                    _ => format_cell_value(value),
                };
                lines.push(format!("- {}: {}", humanize_field_name(key), shown));
            }
        }
        // State note: the open history row is the source of truth where the model has one.
        let children = profile.get("children").and_then(Value::as_object);
        let open_row = children
            .and_then(|c| c.get("RecruitStateHistories"))
            .and_then(|v| v.get("rows"))
            .and_then(Value::as_array)
            .and_then(|rows| rows.iter().find(|r| r.get("EndDate").map(|v| v.is_null()).unwrap_or(true)).cloned());
        let note = if let Some(row) = open_row {
            format!("\n> **Current state comes from the open history row** (EndDate is null), not the stored State column — the stored column can be stale. Open row: {row}.")
        } else if matches!(entity_type, Some("police") | Some("officer")) {
            "\n> **Point-in-time model**: no open history row expected — the stored State column is the current state (last known).".to_string()
        } else {
            "\n> No open state-history row: the stored State column is the only available source for current state.".to_string()
        };
        lines.push(note);
        lines.push(String::new());
        lines.push("## Related records".to_string());
        let mut any_child = false;
        if let Some(children) = children {
            for (table, body) in children {
                any_child = true;
                if let Some(err) = body.get("error").and_then(Value::as_str) {
                    lines.push(format!("### {}\n_query failed: {err}_", humanize_field_name(table)));
                    continue;
                }
                let rows = body.get("rows").and_then(Value::as_array).cloned().unwrap_or_default();
                lines.push(format!("### {} ({})", humanize_field_name(table), rows.len()));
                if let Some(first) = rows.first().and_then(Value::as_object) {
                    let columns: Vec<String> = first.keys().cloned().collect();
                    lines.push(format!("| {} |", columns.join(" | ")));
                    lines.push(format!("| {} |", columns.iter().map(|_| "---").collect::<Vec<_>>().join(" | ")));
                    for row in &rows {
                        let cells: Vec<String> = columns.iter().map(|c| format_cell_value(row.get(c).unwrap_or(&Value::Null))).collect();
                        lines.push(format!("| {} |", cells.join(" | ")));
                    }
                }
                if body.get("truncated") == Some(&Value::Bool(true)) {
                    lines.push("> ⚠ showing at most 20 rows — ask with a filter (DbQuery with a date range) for the full history.".to_string());
                }
            }
        }
        if !any_child {
            lines.push("_None recorded._".to_string());
        }
        Ok(ToolOutput::ok(lines.join("\n")).with_meta(profile))
    }
}

// ---------------------------------------------------------------- meta tools (o144b)
//
// Reference: apps/zcode-cli/packages/core/src/tool/handlers/db-meta.ts. Same gates as the other
// 2P tools (mode, then profile), same verbatim guidance, and the same rule that a tool never
// points the model at a capability this host does not have.

fn reject_unknown(input: &Value, tool: &str, allowed: &[&str]) -> Result<(), ToolError> {
    if let Some(obj) = input.as_object() {
        for key in obj.keys() {
            if !allowed.contains(&key.as_str()) {
                return Err(ToolError::InvalidInput(format!("unknown {tool} argument {key:?}")));
            }
        }
    }
    Ok(())
}

pub struct DbRulesTool {
    pub port: Arc<dyn DbQueryPort>,
}

impl Tool for DbRulesTool {
    fn name(&self) -> &str {
        "DbRules"
    }
    fn description(&self) -> String {
        r#"Read the remote database's business rules, data gotchas, golden queries (ready SQL for common questions) and readme in one call. Call it once at the start of any database conversation: it teaches the schema conventions (active state = open history row, departed recruits need IS NULL filters) and hands you ready SQL for frequent questions. It takes no arguments, and it returns a fixed 60KB excerpt: no rows (DbQuery) and no table structure (DbSchema)."#.to_string()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{},"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        mode_gate(ctx, "DbRules")?;
        profile_gate(&self.port, "DbRules")?;
        reject_unknown(&input, "DbRules", &[])?;
        let result = match self.port.read_rules() {
            Ok(v) => v,
            Err((code, message)) => return Err(ToolError::Failed(format!("{code}: {message}"))),
        };
        let count = result["ruleCount"].as_i64().unwrap_or(0);
        let elapsed = result["elapsedMs"].as_u64().unwrap_or(0);
        // DbRules takes no arguments (`reject_unknown` below allows none), so it cannot be asked for
        // one category: the old text invited a call the schema refuses. Say what happened instead.
        let suffix = if result["truncated"] == true { " — truncated at 60KB; the remainder is not reachable through this tool" } else { "" };
        let rules = result["rules"].as_str().unwrap_or("");
        Ok(ToolOutput::ok(format!("Business rules ({count}, {elapsed}ms){suffix}:\n\n{rules}")).with_meta(result))
    }
}

pub struct DbLookupTool {
    pub port: Arc<dyn DbQueryPort>,
}

impl Tool for DbLookupTool {
    fn name(&self) -> &str {
        "DbLookup"
    }
    fn description(&self) -> String {
        "Translate between entity Ids and human names in the reference tables (governorates, \
         serving units, battalions, companies, qualifications, intakes, officer states). \
         Use it when a question mentions a place/unit name and you need its Id for a WHERE clause, \
         or when a query returned an Id and you need to show its name. Saves you from writing \
         extra DbQuery calls just to resolve references. Search is Arabic-normalized (hamza/alef \
         variants, ta marbuta, alef maqsura all match)."
            .into()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{
            "entityType":{"type":"string","enum":ENTITY_TYPES,"description":"The main entity whose reference tables to search."},
            "id":{"type":"number","description":"Translate this Id into its display name (searches all lookups)."},
            "value":{"type":"string","description":"Search reference names by this fragment (Arabic-normalized)."},
            "limit":{"type":"number","minimum":1,"maximum":50,"description":"Max matches (1-50, default 20)."}
        },"required":["entityType"],"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        mode_gate(ctx, "DbLookup")?;
        profile_gate(&self.port, "DbLookup")?;
        reject_unknown(&input, "DbLookup", &["entityType", "id", "value", "limit"])?;
        let entity_type = match input.get("entityType").and_then(Value::as_str) {
            Some(t) if ENTITY_TYPES.contains(&t) => t,
            Some(t) => return Err(ToolError::InvalidInput(format!("unknown entityType {t:?}"))),
            None => return Err(ToolError::InvalidInput("entityType is required".into())),
        };
        let id = match input.get("id").and_then(Value::as_i64) {
            Some(id) if id > 0 => Some(id),
            Some(_) => return Err(ToolError::InvalidInput("id must be a positive integer".into())),
            None => None,
        };
        let value = input.get("value").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
        if let Some(v) = value {
            if v.chars().count() > 300 {
                return Err(ToolError::InvalidInput("value too long (max 300 chars)".into()));
            }
        }
        let limit = input.get("limit").and_then(Value::as_i64);
        if let Some(l) = limit {
            if !(1..=50).contains(&l) {
                return Err(ToolError::InvalidInput("limit must be between 1 and 50".into()));
            }
        }
        if id.is_none() && value.is_none() {
            return Err(ToolError::InvalidInput("either id (translate to name) or value (search by name) is required".into()));
        }
        let result = match self.port.lookup_entities(entity_type, id, value, limit) {
            Ok(v) => v,
            Err((code, message)) => return Err(ToolError::Failed(format!("{code}: {message}"))),
        };
        let matches = result["matches"].as_array().cloned().unwrap_or_default();
        let elapsed = result["elapsedMs"].as_u64().unwrap_or(0);
        if matches.is_empty() {
            return Ok(ToolOutput::ok(format!(
                "No lookup matches ({elapsed}ms). The value may belong to a table without a label column (e.g. batches), \
                 or the name spelling differs — try DbSearch on the main entity instead."
            ))
            .with_meta(result));
        }
        let searched = result["searchedTable"].as_str().unwrap_or("lookup tables");
        let plus = if result["truncated"] == true { "+" } else { "" };
        let mut lines = vec![format!("Found {}{plus} match(es) in {searched} ({elapsed}ms):", matches.len()), String::new()];
        for m in &matches {
            lines.push(format!(
                "- **{}** (Id: {}) — {}",
                m["display"].as_str().map(str::to_string).unwrap_or_else(|| m["display"].to_string()),
                m["id"].as_i64().map(|i| i.to_string()).unwrap_or_default(),
                m["table"].as_str().unwrap_or("")
            ));
        }
        Ok(ToolOutput::ok(lines.join("\n")).with_meta(result))
    }
}

pub struct DbRelationTool {
    pub port: Arc<dyn DbQueryPort>,
}

impl Tool for DbRelationTool {
    fn name(&self) -> &str {
        "DbRelation"
    }
    fn description(&self) -> String {
        r#"Return a ready-to-run JOIN between two of the remote database's tables, computed from the actual foreign-key graph (a direct FK or a shared junction table). Use it when a question spans two tables and you would otherwise guess the key columns. It returns the join text, not rows - run it with DbQuery."#.to_string()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{
            "fromTable":{"type":"string","description":"First table (name or schema.table)."},
            "toTable":{"type":"string","description":"Second table (name or schema.table)."}
        },"required":["fromTable","toTable"],"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        mode_gate(ctx, "DbRelation")?;
        profile_gate(&self.port, "DbRelation")?;
        reject_unknown(&input, "DbRelation", &["fromTable", "toTable"])?;
        let read = |key: &str| -> Result<String, ToolError> {
            let v = input.get(key).and_then(Value::as_str).map(str::trim).unwrap_or("");
            if v.is_empty() {
                return Err(ToolError::InvalidInput(format!("{key} is required")));
            }
            if v.chars().count() > 120 {
                return Err(ToolError::InvalidInput(format!("{key} too long (max 120 chars)")));
            }
            Ok(v.to_string())
        };
        let from = read("fromTable")?;
        let to = read("toTable")?;
        let result = match self.port.read_relation(&from, &to) {
            Ok(v) => v,
            Err((code, message)) => return Err(ToolError::Failed(format!("{code}: {message}"))),
        };
        let elapsed = result["elapsedMs"].as_u64().unwrap_or(0);
        let via = match result["viaTable"].as_str() {
            Some(v) if !v.is_empty() => format!(" via {v}"),
            _ => " (direct FK)".to_string(),
        };
        let columns = result["joinColumns"]
            .as_array()
            .map(|c| c.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "))
            .unwrap_or_default();
        let path = result["path"].as_str().unwrap_or("");
        Ok(ToolOutput::ok(format!("JOIN path{via} ({elapsed}ms):\n\n```sql\n{path}\n```\nJoin columns: {columns}")).with_meta(result))
    }
}

pub struct DbStatusTool {
    pub port: Arc<dyn DbQueryPort>,
}

impl Tool for DbStatusTool {
    fn name(&self) -> &str {
        "DbStatus"
    }
    fn description(&self) -> String {
        "Get the current status of many entities in ONE call. Use it for 'what is the status of \
         these recruits/officers today?' — it applies the correct semantics per entity type \
         (recruits: open period with end-date-as-return; police/officers: daily point-in-time \
         records) and returns Arabic labels. Optionally pass entityIds to limit, or entityType \
         to switch (recruit/centerforce/police/officer/temporary). 'موجود' means no active \
         history row — never a stored State=1."
            .into()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{
            "entityType":{"type":"string","enum":ENTITY_TYPES,"description":"Which entity type to report (default recruit)."},
            "entityIds":{"type":"array","items":{"type":"number"},"description":"Limit the report to these ids (max 100)."}
        },"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        mode_gate(ctx, "DbStatus")?;
        profile_gate(&self.port, "DbStatus")?;
        reject_unknown(&input, "DbStatus", &["entityType", "entityIds"])?;
        let entity_type = match input.get("entityType").and_then(Value::as_str) {
            Some(t) if ENTITY_TYPES.contains(&t) => Some(t),
            Some(t) => return Err(ToolError::InvalidInput(format!("unknown entityType {t:?}"))),
            None => None,
        };
        let entity_ids: Option<Vec<i64>> = match input.get("entityIds") {
            None | Some(Value::Null) => None,
            Some(Value::Array(items)) => {
                if items.len() > 100 {
                    return Err(ToolError::InvalidInput("entityIds accepts at most 100 ids".into()));
                }
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    match item.as_i64() {
                        Some(id) if id > 0 => out.push(id),
                        _ => return Err(ToolError::InvalidInput("entityIds must be positive integers".into())),
                    }
                }
                Some(out)
            }
            Some(_) => return Err(ToolError::InvalidInput("entityIds must be an array of positive integers".into())),
        };
        let result = match self.port.read_status(entity_type, entity_ids.as_deref()) {
            Ok(v) => v,
            // The reference's own wording for a host whose server bundle predates DbStatus.
            Err((code, _)) if code == "unsupported" => {
                return Err(ToolError::Failed("DbStatus is not supported by this host (old server bundle).".into()))
            }
            Err((code, message)) => return Err(ToolError::Failed(format!("{code}: {message}"))),
        };
        let rows = result["rows"].as_array().cloned().unwrap_or_default();
        let date = result["date"].as_str().unwrap_or("");
        let elapsed = result["elapsedMs"].as_u64().unwrap_or(0);
        let suffix = if result["truncated"] == true { " (truncated at 100)" } else { "" };
        let noun = if rows.len() == 1 { "entity" } else { "entities" };
        let mut lines = vec![format!("Statuses on {date}{suffix} — {} {noun} ({elapsed}ms):", rows.len()), String::new()];
        for row in &rows {
            let display = row["display"].as_str().map(str::to_string).unwrap_or_else(|| row["display"].to_string());
            let id = row["entityId"].as_i64().map(|i| i.to_string()).unwrap_or_default();
            let status = row["status"].as_str().unwrap_or("");
            let since = row["since"].as_str().map(|s| format!(" (since {s})")).unwrap_or_default();
            let until = row["endDate"].as_str().map(|s| format!(" (until {s})")).unwrap_or_default();
            lines.push(format!("- **{display}** (Id: {id}) → **{status}**{since}{until}"));
        }
        Ok(ToolOutput::ok(lines.join("\n")).with_meta(result))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perm::{DenyAsker, Permissions};
    use crate::ToolCtx;
    use reev_agent_core::types::Mode as EngineMode;
    use std::sync::Arc;

    struct MockPort {
        available: bool,
        result: Value,
    }
    impl DbQueryPort for MockPort {
        fn available(&self) -> bool {
            self.available
        }
        fn query(&self, _sql: &str) -> Result<Value, (String, String)> {
            Ok(self.result.clone())
        }
        fn schema(&self, _scope: Option<&str>) -> Result<Value, (String, String)> {
            Ok(self.result.clone())
        }
        fn search_entities(&self, _q: &str, _limit: Option<i64>, _t: Option<&str>) -> Result<Value, (String, String)> {
            Ok(self.result.clone())
        }
        fn read_entity_profile(&self, _id: i64, _t: Option<&str>) -> Result<Value, (String, String)> {
            Ok(self.result.clone())
        }
    }

    fn ctx(mode: EngineMode) -> ToolCtx {
        let c = ToolCtx::new("/tmp", Permissions::new(crate::perm::Mode::Yolo, vec![]), Arc::new(DenyAsker));
        *c.session_mode.lock().unwrap_or_else(|e| e.into_inner()) = mode;
        c
    }

    fn ok_result() -> Value {
        serde_json::json!({
            "columns": [{"name": "id", "type": "Int4"}],
            "rows": [{"id": 1}],
            "truncated": false,
            "rowCount": 1,
            "elapsedMs": 3
        })
    }

    /// The contract's DbSchema takes exactly `scope`, and that scope is one of business or all.
    /// The registered schema took any string and described "only all is supported today" - our
    /// claim about the host's code, which nothing here can keep true. The tool passes the scope
    /// straight to the host, so the description now says that and the enum is the contract's.
    #[test]
    fn dbschema_declares_the_contracts_scope_enum_and_is_closed() {
        let tool = DbSchemaTool { port: Arc::new(MockPort { available: true, result: json!({"tableCount": 0, "schema": ""}) }) };
        let schema = tool.input_schema();
        assert_eq!(schema["additionalProperties"], json!(false), "the registered schema is closed: {schema}");
        assert_eq!(schema["properties"]["scope"]["enum"], json!(["business", "all"]), "the enum is the contract's: {schema}");
        let d = schema["properties"]["scope"]["description"].as_str().unwrap_or("");
        assert!(!d.contains("only"), "the description does not claim what the host supports: {d}");
        assert!(d.contains("host"), "it says who decides: {d}");
        let mut r = crate::Registry::new();
        r.register(Arc::new(tool));
        let bad = r.execute(&ctx(EngineMode::Twop), "DbSchema", json!({"scope": "everything"}));
        assert!(bad.is_error, "a scope outside the enum is refused: {}", bad.text);
        let ok = r.execute(&ctx(EngineMode::Twop), "DbSchema", json!({"scope": "all"}));
        assert!(!ok.is_error, "a declared scope passes the schema: {}", ok.text);
    }

    /// The contract says DbQuery takes exactly `sql`; the registered schema declared nothing, so
    /// `{"sql": "...", "limit": 5}` was accepted and the model believed it had set a limit that
    /// does not exist. Declared equals enforced: the schema is closed and the registry refuses
    /// the undeclared key by name.
    #[test]
    fn dbquery_is_closed_and_refuses_an_undeclared_argument() {
        let tool = DbQueryTool { port: Arc::new(MockPort { available: true, result: json!({"rows": []}) }) };
        let schema = tool.input_schema();
        assert_eq!(schema["additionalProperties"], json!(false), "the registered schema is closed: {schema}");
        let mut r = crate::Registry::new();
        r.register(Arc::new(tool));
        let out = r.execute(&ctx(EngineMode::Twop), "DbQuery", json!({"sql": "select 1", "limit": 5}));
        assert!(out.is_error, "an undeclared argument is refused: {}", out.text);
        assert!(out.text.contains("`limit`"), "the refusal names the key it refused: {}", out.text);
        assert!(out.text.contains("`sql`"), "and the key it accepts: {}", out.text);
        let ok = r.execute(&ctx(EngineMode::Twop), "DbQuery", json!({"sql": "select 1"}));
        assert!(!ok.is_error, "the declared call still works: {}", ok.text);
    }

    /// Port for the meta tools: each capability answers with a prepared payload, and a missing
    /// capability answers like a host that never implemented it.
    struct MetaPort {
        rules: Option<Value>,
        lookup: Option<Value>,
        relation: Option<Value>,
        status: Option<Result<Value, (String, String)>>,
    }
    impl DbQueryPort for MetaPort {
        fn available(&self) -> bool {
            true
        }
        fn query(&self, _sql: &str) -> Result<Value, (String, String)> {
            Err(("query_failed".into(), "unused".into()))
        }
        fn schema(&self, _scope: Option<&str>) -> Result<Value, (String, String)> {
            Err(("query_failed".into(), "unused".into()))
        }
        fn search_entities(&self, _q: &str, _l: Option<i64>, _t: Option<&str>) -> Result<Value, (String, String)> {
            Err(("query_failed".into(), "unused".into()))
        }
        fn read_entity_profile(&self, _id: i64, _t: Option<&str>) -> Result<Value, (String, String)> {
            Err(("query_failed".into(), "unused".into()))
        }
        fn read_rules(&self) -> Result<Value, (String, String)> {
            match &self.rules {
                Some(v) => Ok(v.clone()),
                None => Err(("unsupported".into(), "readRules is not supported by this host".into())),
            }
        }
        fn lookup_entities(&self, _e: &str, _id: Option<i64>, _v: Option<&str>, _l: Option<i64>) -> Result<Value, (String, String)> {
            match &self.lookup {
                Some(v) => Ok(v.clone()),
                None => Err(("unsupported".into(), "lookupEntities is not supported by this host".into())),
            }
        }
        fn read_relation(&self, _f: &str, _t: &str) -> Result<Value, (String, String)> {
            match &self.relation {
                Some(v) => Ok(v.clone()),
                None => Err(("unsupported".into(), "readRelation is not supported by this host".into())),
            }
        }
        fn read_status(&self, _e: Option<&str>, _ids: Option<&[i64]>) -> Result<Value, (String, String)> {
            match &self.status {
                Some(v) => v.clone(),
                None => Err(("unsupported".into(), "readStatus is not supported by this host".into())),
            }
        }
    }

    fn meta_port() -> MetaPort {
        MetaPort {
            rules: Some(serde_json::json!({
                "rules": "## قواعد العمل\n### GQ1\nالاستعلام",
                "truncated": false,
                "ruleCount": 1,
                "elapsedMs": 4
            })),
            lookup: Some(serde_json::json!({
                "matches": [{"id": 12, "display": "دمياط", "table": "dbo.Governorates"}],
                "searchedTable": "dbo.Governorates",
                "truncated": false,
                "elapsedMs": 6
            })),
            relation: Some(serde_json::json!({
                "path": "SELECT * FROM [dbo].[NewRecruits] AS a\nJOIN [dbo].[Governorates] AS b ON b.[Id] = a.[GovernorateId];",
                "viaTable": null,
                "joinColumns": ["GovernorateId", "Id"],
                "elapsedMs": 8
            })),
            status: Some(Ok(serde_json::json!({
                "date": "2026-12-03",
                "rows": [{"entityType": "recruit", "entityId": 7, "display": "أحمد", "status": "مسجل", "since": "2026-01-02", "endDate": null}],
                "truncated": false,
                "elapsedMs": 9
            }))),
        }
    }

    #[test]
    fn dbrules_renders_the_header_and_declares_truncation() {
        let port: Arc<dyn DbQueryPort> = Arc::new(meta_port());
        let tool = DbRulesTool { port };
        let out = tool.call(&ctx(EngineMode::Twop), serde_json::json!({})).expect("rules render");
        let text = out.text.clone();
        assert!(text.starts_with("Business rules (1, 4ms):"), "{text}");
        assert!(text.contains("## قواعد العمل"), "{text}");

        let truncated: Arc<dyn DbQueryPort> = Arc::new(MetaPort {
            rules: Some(serde_json::json!({"rules": "x", "truncated": true, "ruleCount": 40, "elapsedMs": 2})),
            lookup: None,
            relation: None,
            status: None,
        });
        let tool = DbRulesTool { port: truncated };
        let out = tool.call(&ctx(EngineMode::Twop), serde_json::json!({})).expect("truncated rules render");
        assert!(out.text.clone().contains("truncated at 60KB"), "the cap is declared, not silent: {}", out.text.clone());
        // It takes no arguments (`dbrules_rejects_arguments_and_is_twop_only` proves a category is
        // refused), so the truncation note must not tell the model to ask for one.
        assert!(!out.text.contains("ask for a specific category"), "the note invites an argument the schema refuses: {}", out.text);
    }

    #[test]
    fn dbrules_rejects_arguments_and_is_twop_only() {
        let port: Arc<dyn DbQueryPort> = Arc::new(meta_port());
        let tool = DbRulesTool { port: port.clone() };
        assert!(tool.call(&ctx(EngineMode::Twop), serde_json::json!({"category": "Readme"})).is_err(), "DbRules takes no arguments");
        let err = tool.call(&ctx(EngineMode::Build), serde_json::json!({})).expect_err("build mode is gated");
        assert!(err.to_string().contains("only in 2P Mode"), "{err}");
    }

    #[test]
    fn dblookup_needs_an_id_or_a_value_and_renders_matches() {
        let port: Arc<dyn DbQueryPort> = Arc::new(meta_port());
        let tool = DbLookupTool { port };
        let err = tool.call(&ctx(EngineMode::Twop), serde_json::json!({"entityType": "recruit"})).expect_err("id or value");
        assert!(err.to_string().contains("either id (translate to name) or value (search by name) is required"), "{err}");
        assert!(tool.call(&ctx(EngineMode::Twop), serde_json::json!({"entityType": "recruit", "limit": 4})).is_err());
        assert!(tool.call(&ctx(EngineMode::Twop), serde_json::json!({"entityType": "not-an-entity", "id": 1})).is_err());
        let out = tool.call(&ctx(EngineMode::Twop), serde_json::json!({"entityType": "recruit", "value": "دمياط"})).expect("lookup renders");
        let text = out.text.clone();
        assert!(text.starts_with("Found 1 match(es) in dbo.Governorates (6ms):"), "{text}");
        assert!(text.contains("- **دمياط** (Id: 12) — dbo.Governorates"), "{text}");
    }

    #[test]
    fn dblookup_zero_matches_names_the_next_step() {
        let port: Arc<dyn DbQueryPort> = Arc::new(MetaPort {
            rules: None,
            lookup: Some(serde_json::json!({"matches": [], "searchedTable": null, "truncated": false, "elapsedMs": 5})),
            relation: None,
            status: None,
        });
        let tool = DbLookupTool { port };
        let out = tool.call(&ctx(EngineMode::Twop), serde_json::json!({"entityType": "recruit", "value": "zzz"})).expect("empty lookup");
        assert!(out.text.clone().contains("try DbSearch on the main entity instead"), "{}", out.text.clone());
    }

    #[test]
    fn dbrelation_renders_a_runnable_fence_and_the_join_columns() {
        let port: Arc<dyn DbQueryPort> = Arc::new(meta_port());
        let tool = DbRelationTool { port };
        let out = tool.call(&ctx(EngineMode::Twop), serde_json::json!({"fromTable": "NewRecruits", "toTable": "Governorates"})).expect("relation renders");
        let text = out.text.clone();
        assert!(text.starts_with("JOIN path (direct FK) (8ms):"), "{text}");
        assert!(text.contains("```sql"), "{text}");
        assert!(text.contains("Join columns: GovernorateId, Id"), "{text}");
        assert!(tool.call(&ctx(EngineMode::Twop), serde_json::json!({"fromTable": "NewRecruits"})).is_err(), "toTable is required");
    }

    #[test]
    fn dbstatus_renders_rows_and_maps_an_old_bundle_honestly() {
        let port: Arc<dyn DbQueryPort> = Arc::new(meta_port());
        let tool = DbStatusTool { port };
        let out = tool.call(&ctx(EngineMode::Twop), serde_json::json!({"entityIds": [7]})).expect("status renders");
        let text = out.text.clone();
        assert!(text.starts_with("Statuses on 2026-12-03 — 1 entity (9ms):"), "{text}");
        assert!(text.contains("- **أحمد** (Id: 7) → **مسجل** (since 2026-01-02)"), "{text}");

        // A host that never implemented readStatus gets the reference's own wording, not a dead end.
        let old: Arc<dyn DbQueryPort> = Arc::new(MetaPort { rules: None, lookup: None, relation: None, status: None });
        let tool = DbStatusTool { port: old };
        let err = tool.call(&ctx(EngineMode::Twop), serde_json::json!({})).expect_err("old bundle");
        assert!(err.to_string().contains("DbStatus is not supported by this host (old server bundle)."), "{err}");
    }

    #[test]
    fn dbstatus_rejects_bad_id_lists() {
        let port: Arc<dyn DbQueryPort> = Arc::new(meta_port());
        let tool = DbStatusTool { port };
        assert!(tool.call(&ctx(EngineMode::Twop), serde_json::json!({"entityIds": [0]})).is_err(), "ids are positive");
        assert!(tool.call(&ctx(EngineMode::Twop), serde_json::json!({"entityIds": "7"})).is_err(), "entityIds is an array");
        let many: Vec<i64> = (1..=101).collect();
        assert!(tool.call(&ctx(EngineMode::Twop), serde_json::json!({"entityIds": many})).is_err(), "100 ids max");
    }

    #[test]
    fn dbquery_is_twop_only() {
        let t = DbQueryTool { port: Arc::new(MockPort { available: true, result: ok_result() }) };
        let err = t.call(&ctx(EngineMode::Build), serde_json::json!({"sql": "select 1"})).unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("only in 2P Mode, ask the user to switch"), "reference wording: {msg}");
    }

    /// A host that answers only `available` still gets a named cause: the default state() must not
    /// claim a pool or a secret it does not have.
    #[test]
    fn refusal_names_the_real_cause() {
        struct StatePort(DbPortState);
        impl DbQueryPort for StatePort {
            fn available(&self) -> bool {
                matches!(self.0, DbPortState::Ready)
            }
            fn state(&self) -> DbPortState {
                self.0.clone()
            }
            fn query(&self, _sql: &str) -> Result<Value, (String, String)> {
                Ok(ok_result())
            }
            fn schema(&self, _s: Option<&str>) -> Result<Value, (String, String)> {
                Ok(ok_result())
            }
            fn search_entities(&self, _q: &str, _l: Option<i64>, _t: Option<&str>) -> Result<Value, (String, String)> {
                Ok(ok_result())
            }
            fn read_entity_profile(&self, _id: i64, _t: Option<&str>) -> Result<Value, (String, String)> {
                Ok(ok_result())
            }
        }
        let call = |s: DbPortState| {
            let t = DbQueryTool { port: Arc::new(StatePort(s)) };
            format!("{}", t.call(&ctx(EngineMode::Twop), serde_json::json!({"sql": "select 1"})).unwrap_err())
        };
        let no_secret = call(DbPortState::NoSecret);
        assert!(no_secret.contains("password is missing"), "{no_secret}");
        assert!(no_secret.contains("Settings -> Remote Database (2P Mode)"), "{no_secret}");
        let down = call(DbPortState::PoolDown("login failed for user 'readonly'".into()));
        assert!(down.contains("connection the app opened at startup is down"), "{down}");
        assert!(down.contains("login failed for user 'readonly'"), "the driver's own words survive: {down}");
        assert!(down.contains("run Test"), "names the action that reopens it: {down}");
        let none = call(DbPortState::NotConfigured);
        assert!(none.contains("no 2P database configured"), "{none}");
        assert!(none.contains("Test and Save"), "{none}");
    }

    #[test]
    fn dbquery_requires_a_profile() {
        let t = DbQueryTool { port: Arc::new(MockPort { available: false, result: ok_result() }) };
        let err = t.call(&ctx(EngineMode::Twop), serde_json::json!({"sql": "select 1"})).unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("no 2P database configured"), "must name the missing profile: {msg}");
        assert!(msg.contains("Settings -> Remote Database (2P Mode)"), "must name where to fix it: {msg}");
    }

    #[test]
    fn dbquery_renders_rows_and_declares_truncation() {
        let mut r = ok_result();
        r["truncated"] = serde_json::json!(true);
        let t = DbQueryTool { port: Arc::new(MockPort { available: true, result: r }) };
        let out = t.call(&ctx(EngineMode::Twop), serde_json::json!({"sql": "select id from t"})).unwrap();
        assert!(!out.is_error);
        assert!(out.text.starts_with("TRUNCATED"), "truncation must be declared first: {}", out.text);
        assert!(out.text.contains("\"id\": 1"));
        assert_eq!(out.meta["rowCount"], 1);
    }

    #[test]
    fn dbschema_surfaces_table_count_and_truncation() {
        let r = serde_json::json!({
            "schema": "dbo.T(id int PK)\n",
            "truncated": true,
            "tableCount": 1,
            "elapsedMs": 2
        });
        let t = DbSchemaTool { port: Arc::new(MockPort { available: true, result: r }) };
        let out = t.call(&ctx(EngineMode::Twop), serde_json::json!({})).unwrap();
        assert!(out.text.starts_with("TRUNCATED"));
        assert!(out.text.contains("1 tables"));
        assert!(out.text.contains("dbo.T(id int PK)"));
    }

    #[test]
    fn dbschema_is_twop_only_too() {
        let t = DbSchemaTool { port: Arc::new(MockPort { available: true, result: ok_result() }) };
        assert!(t.call(&ctx(EngineMode::Plan), serde_json::json!({})).is_err());
    }

    #[test]
    fn port_errors_reach_the_model_with_their_code() {
        struct Failing;
        impl DbQueryPort for Failing {
            fn available(&self) -> bool {
                true
            }
            fn query(&self, _sql: &str) -> Result<Value, (String, String)> {
                Err(("read_only_violation".into(), "blocked (insert)".into()))
            }
            fn schema(&self, _scope: Option<&str>) -> Result<Value, (String, String)> {
                Err(("query_timeout".into(), "query exceeded 15s".into()))
            }
            fn search_entities(&self, _q: &str, _limit: Option<i64>, _t: Option<&str>) -> Result<Value, (String, String)> {
                Err(("query_timeout".into(), "query exceeded 15s".into()))
            }
            fn read_entity_profile(&self, _id: i64, _t: Option<&str>) -> Result<Value, (String, String)> {
                Err(("entity_not_found".into(), "no such entity".into()))
            }
        }
        let t = DbQueryTool { port: Arc::new(Failing) };
        let err = t.call(&ctx(EngineMode::Twop), serde_json::json!({"sql": "insert into t values (1)"})).unwrap_err();
        assert!(format!("{err}").contains("read_only_violation"));
    }

    fn search_result() -> Value {
        serde_json::json!({
            "total": 2, "shown": 2, "truncated": false,
            "rows": [
                {"entityId": 7, "display": "أحمد محمد", "identifiers": {"PoliceNumber": "12345"},
                 "attributes": {}, "labels": {"GovernorateId": "الجيزة"}, "dates": {"ArrivalDate": "2026-01-02T00:00:00"}, "entityType": "recruit"},
                {"entityId": 9, "display": "أحمد علي", "identifiers": {}, "attributes": {}, "labels": {}, "dates": {}}
            ],
            "searchedColumns": ["Name", "PoliceNumber"],
            "elapsedMs": 12
        })
    }

    #[test]
    fn dbsearch_formats_rows_with_type_badge_labels_and_dates() {
        let t = DbSearchTool { port: Arc::new(MockPort { available: true, result: search_result() }) };
        let out = t.call(&ctx(EngineMode::Twop), serde_json::json!({"query": "أحمد"})).unwrap();
        assert!(out.text.starts_with("Found 2 match(es) — showing all 2."), "{}", out.text);
        assert!(out.text.contains("- **أحمد محمد** (id: 7) [recruit]"));
        assert!(out.text.contains("Police Number: 12345"), "identifiers are humanized: {}", out.text);
        assert!(out.text.contains("Governorate: الجيزة"), "labels drop the Id suffix: {}", out.text);
        assert!(out.text.contains("Arrival Date: 2026-01-02"), "dates are day-precision: {}", out.text);
        assert!(out.text.contains("call DbProfile with the entityId"));
    }

    #[test]
    fn dbsearch_declares_truncation_and_guides_narrowing() {
        let mut r = search_result();
        r["truncated"] = serde_json::json!(true);
        r["total"] = serde_json::json!(60);
        let t = DbSearchTool { port: Arc::new(MockPort { available: true, result: r }) };
        let out = t.call(&ctx(EngineMode::Twop), serde_json::json!({"query": "أحمد"})).unwrap();
        assert!(out.text.contains("Found 60 match(es) — showing first 2."));
        assert!(out.text.contains("Narrow the query"));
    }

    #[test]
    fn dbsearch_zero_matches_says_what_is_covered() {
        let r = serde_json::json!({"total": 0, "shown": 0, "truncated": false, "rows": [], "searchedColumns": ["Name", "PoliceNumber"], "elapsedMs": 4});
        let t = DbSearchTool { port: Arc::new(MockPort { available: true, result: r }) };
        let out = t.call(&ctx(EngineMode::Twop), serde_json::json!({"query": "زيد"})).unwrap();
        assert!(out.text.contains("No matches for \"زيد\" in Name, PoliceNumber (4ms)."));
        assert!(out.text.contains("Arabic-normalized on both sides"));
    }

    #[test]
    fn dbsearch_rejects_unknown_arguments_and_bad_entity_type() {
        let t = DbSearchTool { port: Arc::new(MockPort { available: true, result: search_result() }) };
        assert!(t.call(&ctx(EngineMode::Twop), serde_json::json!({"query": "x", "nope": 1})).is_err());
        assert!(t.call(&ctx(EngineMode::Twop), serde_json::json!({"query": "x", "entityType": "alien"})).is_err());
        assert!(t.call(&ctx(EngineMode::Twop), serde_json::json!({"query": ""})).is_err());
    }

    #[test]
    fn dbsearch_and_dbprofile_are_twop_only() {
        let t = DbSearchTool { port: Arc::new(MockPort { available: true, result: search_result() }) };
        assert!(format!("{}", t.call(&ctx(EngineMode::Build), serde_json::json!({"query": "x"})).unwrap_err()).contains("2P Mode"));
        let p = DbProfileTool { port: Arc::new(MockPort { available: true, result: search_result() }) };
        assert!(p.call(&ctx(EngineMode::Build), serde_json::json!({"entityId": 1})).is_err());
    }

    #[test]
    fn dbprofile_flags_the_open_state_row() {
        let profile = serde_json::json!({
            "entityId": 7, "display": "أحمد محمد", "elapsedMs": 9,
            "fields": {"Name": "أحمد محمد", "Custody": null, "GovernorateId": 3},
            "labels": {"GovernorateId": "الجيزة"},
            "children": {"RecruitStateHistories": {"rows": [
                {"Id": 2, "StartDate": "2024-01-01", "EndDate": null},
                {"Id": 1, "StartDate": "2020-01-01", "EndDate": "2021-01-01"}
            ], "truncated": false}}
        });
        let t = DbProfileTool { port: Arc::new(MockPort { available: true, result: profile }) };
        let out = t.call(&ctx(EngineMode::Twop), serde_json::json!({"entityId": 7, "entityType": "recruit"})).unwrap();
        assert!(out.text.starts_with("# أحمد محمد (id: 7) — 9ms"));
        assert!(out.text.contains("- Governorate Id: 3 — الجيزة"), "label rides on the fk field: {}", out.text);
        assert!(out.text.contains("Current state comes from the open history row"));
        assert!(out.text.contains("### Recruit State Histories (2)"));
        assert!(out.text.contains("| EndDate |"), "child tables render as markdown: {}", out.text);
    }

    #[test]
    fn dbprofile_uses_the_point_in_time_note_for_police() {
        let profile = serde_json::json!({"entityId": 3, "display": "ضابط", "elapsedMs": 2, "fields": {"Name": "ضابط"}, "labels": {}, "children": {}});
        let t = DbProfileTool { port: Arc::new(MockPort { available: true, result: profile }) };
        let out = t.call(&ctx(EngineMode::Twop), serde_json::json!({"entityId": 3, "entityType": "officer"})).unwrap();
        assert!(out.text.contains("Point-in-time model"));
        assert!(out.text.contains("_None recorded._"));
    }

    #[test]
    fn dbprofile_declares_child_truncation() {
        let profile = serde_json::json!({
            "entityId": 7, "display": "x", "elapsedMs": 1, "fields": {}, "labels": {},
            "children": {"Detentions": {"rows": [{"Id": 1}], "truncated": true}}
        });
        let t = DbProfileTool { port: Arc::new(MockPort { available: true, result: profile }) };
        let out = t.call(&ctx(EngineMode::Twop), serde_json::json!({"entityId": 7})).unwrap();
        assert!(out.text.contains("showing at most 20 rows"));
    }
}
