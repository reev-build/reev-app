//! 2P mode database tools (spec §34): DbQuery + DbSchema over the host's DbQueryPort.
//! Reference: apps/zcode-cli db-query.ts. The tools are surfaced only in twop mode (engine gate)
//! and re-check the mode and the profile at call time with the reference's verbatim guidance -
//! the error text always names the real fix, never a dead end.

use crate::ports::DbQueryPort;
use crate::{Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Value};
use std::sync::Arc;

fn mode_gate(ctx: &ToolCtx, tool: &str) -> Result<(), ToolError> {
    let mode = *ctx.session_mode.lock().unwrap_or_else(|e| e.into_inner());
    if mode != reev_agent_core::types::Mode::Twop {
        return Err(ToolError::Failed(format!(
            "{tool} is available only in 2P Mode. Ask the user to switch the composer mode to 2P Mode, then retry."
        )));
    }
    Ok(())
}

fn profile_gate(port: &Arc<dyn DbQueryPort>, tool: &str) -> Result<(), ToolError> {
    if !port.available() {
        return Err(ToolError::Failed(format!(
            "{tool} is not available — the remote database profile is missing. Ask the user to configure it in Settings (2P Mode)."
        )));
    }
    Ok(())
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
        "Execute a read-only SELECT query against the remote database configured in Settings (2P Mode). \
         The connection is read-only — write statements (INSERT/UPDATE/DELETE/DDL) are rejected. \
         Results are capped at 200 rows; prefer explicit column lists, WHERE filters, TOP and aggregation."
            .into()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{"sql":{"type":"string","description":"A single read-only SELECT statement"}},"required":["sql"]})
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
        "Explore the remote database schema: tables with columns, data types, primary keys and nullability. \
         Call this before writing your first query — never guess column names."
            .into()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{"scope":{"type":"string","description":"Optional: only \"all\" is supported today (every user table)"}}})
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
            "query":{"type":"string","description":"Name fragment (one or more parts), police number, or phone fragment. Arabic spelling variants are handled automatically."},
            "limit":{"type":"number","description":"Max rows to display (1-50, default 15). The true total is always reported separately."},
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

    #[test]
    fn dbquery_is_twop_only() {
        let t = DbQueryTool { port: Arc::new(MockPort { available: true, result: ok_result() }) };
        let err = t.call(&ctx(EngineMode::Build), serde_json::json!({"sql": "select 1"})).unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("2P Mode"), "must name the 2P Mode fix: {msg}");
        assert!(msg.contains("switch the composer mode"));
    }

    #[test]
    fn dbquery_requires_a_profile() {
        let t = DbQueryTool { port: Arc::new(MockPort { available: false, result: ok_result() }) };
        let err = t.call(&ctx(EngineMode::Twop), serde_json::json!({"sql": "select 1"})).unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("profile is missing"), "must point at Settings (2P Mode): {msg}");
        assert!(msg.contains("Settings (2P Mode)"));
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
