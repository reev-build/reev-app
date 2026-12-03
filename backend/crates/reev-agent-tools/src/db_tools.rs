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
        }
        let t = DbQueryTool { port: Arc::new(Failing) };
        let err = t.call(&ctx(EngineMode::Twop), serde_json::json!({"sql": "insert into t values (1)"})).unwrap_err();
        assert!(format!("{err}").contains("read_only_violation"));
    }
}
