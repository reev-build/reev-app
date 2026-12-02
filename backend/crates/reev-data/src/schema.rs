//! Baseline reconciliation: brings the listed tables/indexes up to the frozen final schema
//! (spec Appendix A) additively: create missing tables, add missing columns, create missing
//! indexes. Never drops or rewrites data.
use crate::error::Result;
use rusqlite::Connection;

/// Baseline DDL of tasks-index.sqlite, before the 0008 additions. The repo baseline file is stale.
pub const TASKS_INDEX_BASELINE: &str = include_str!("../baseline/tasks-index.sql");
/// Post-0008 additions (`ensureD38PerformanceIndexes` + `ensureTaskAutoDeleteSchema` in schema.ts);
/// the repo baseline file predates 0008. Applied on top of the baseline when reconciling.
pub const TASKS_INDEX_0008: &str = include_str!("../baseline/tasks-index-0008.sql");
/// Baseline DDL of the CLI session store. Exported for reference; not used elsewhere in this crate. The Rust host never writes that database.
pub const CLI_STORE_BASELINE: &str = include_str!("../baseline/cli-store.sql");

/// Has table.
pub fn has_table(conn: &Connection, name: &str) -> Result<bool> {
    Ok(conn.query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?1", [name], |r| r.get::<_, i64>(0))? > 0)
}

/// Has column.
pub fn has_column(conn: &Connection, table: &str, col: &str) -> Result<bool> {
    if !has_table(conn, table)? {
        return Ok(false);
    }
    Ok(conn.query_row(
        "SELECT count(*) FROM pragma_table_info(?1) WHERE name=?2",
        [table, col],
        |r| r.get::<_, i64>(0),
    )? > 0)
}

/// Reconcile `tables` (and indexes on them) to `baseline_sql`. Returns names of columns added.
pub fn reconcile(conn: &Connection, baseline_sql: &str, tables: &[&str]) -> Result<Vec<(String, String)>> {
    reconcile_except(conn, baseline_sql, tables, &[])
}

/// `skip_indexes` are created later by a data step (e.g. idx_tasks_host_task after the duplicate check).
pub fn reconcile_except(conn: &Connection, baseline_sql: &str, tables: &[&str], skip_indexes: &[&str]) -> Result<Vec<(String, String)>> {
    let base = Connection::open_in_memory()?;
    base.execute_batch(baseline_sql)?;
    let mut added = Vec::new();
    for t in tables {
        let ddl: Option<String> = base
            .query_row("SELECT sql FROM sqlite_master WHERE type='table' AND name=?1", [t], |r| r.get(0))
            .ok();
        let Some(ddl) = ddl else { continue };
        if !has_table(conn, t)? {
            conn.execute_batch(&ddl)?;
            continue;
        }
        let mut st = base.prepare("SELECT name, type, \"notnull\", dflt_value, pk FROM pragma_table_info(?1)")?;
        let cols: Vec<(String, String, i64, Option<String>, i64)> = st
            .query_map([t], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
            .collect::<std::result::Result<_, _>>()?;
        for (name, ty, notnull, dflt, pk) in cols {
            if has_column(conn, t, &name)? || pk > 0 {
                continue;
            }
            let mut def = format!("ALTER TABLE \"{t}\" ADD COLUMN \"{name}\" {ty}");
            if notnull == 1 {
                def.push_str(" NOT NULL");
            }
            if let Some(d) = dflt {
                def.push_str(&format!(" DEFAULT {d}"));
            }
            conn.execute_batch(&def)?;
            added.push((t.to_string(), name));
        }
    }
    let mut st = base.prepare("SELECT name, tbl_name, sql FROM sqlite_master WHERE type='index' AND sql IS NOT NULL")?;
    let idx: Vec<(String, String, String)> =
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?;
    for (name, tbl, sql) in idx {
        if !tables.contains(&tbl.as_str()) || skip_indexes.contains(&name.as_str()) {
            continue;
        }
        let exists: i64 =
            conn.query_row("SELECT count(*) FROM sqlite_master WHERE type='index' AND name=?1", [&name], |r| r.get(0))?;
        if exists > 0 {
            continue;
        }
        let sql = sql.replacen("CREATE UNIQUE INDEX", "CREATE UNIQUE INDEX IF NOT EXISTS", 1).replacen(
            "CREATE INDEX",
            "CREATE INDEX IF NOT EXISTS",
            1,
        );
        match conn.execute_batch(&sql) {
            Ok(()) => {}
            // 0001 creates idx_off_peak_bound_active only if no duplicate active bindings exist.
            Err(_) if name == "idx_off_peak_bound_active" => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(added)
}
