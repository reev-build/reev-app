//! Frozen migration definitions for every scope. SQL text is byte-exact from the Node build
//! (`include_str!` of files extracted from the real TS), so checksums equal the golden table.
use crate::defs_gen::*;
use crate::error::{DataError, Result};
use crate::migrate::Migration;
use crate::schema::{has_column, has_table, reconcile, reconcile_except, TASKS_INDEX_BASELINE};
use rusqlite::Connection;

fn build(raw: &[Raw], apply: fn(&str) -> Option<crate::migrate::ApplyFn>) -> Vec<Migration> {
    raw.iter()
        .map(|(id, prev, ver, touched, sql)| Migration {
            id,
            previous_ids: prev,
            app_version: ver,
            touched_tables: touched,
            sql: (*sql).to_string(),
            apply: apply(id),
        })
        .collect()
}

// ---------------- cli-store (db.sqlite) ----------------
fn cli_apply(id: &str) -> Option<crate::migrate::ApplyFn> {
    match id {
        // Column-presence guarded; the sql text is only the identity (spec section 4).
        "0023_session_soft_delete_outcome" => Some(|c: &Connection| {
            if !has_column(c, "session", "time_deleted")? {
                c.execute_batch("alter table session add column time_deleted integer")?;
            }
            if !has_column(c, "session", "last_outcome")? {
                c.execute_batch("alter table session add column last_outcome text")?;
            }
            Ok(())
        }),
        _ => None,
    }
}
/// Cli store.
pub fn cli_store() -> Vec<Migration> {
    build(CLI_STORE, cli_apply)
}

// ---------------- tasks scopes (tasks-index.sqlite, ledger tasks_schema_migration) ----------------

fn tasks_apply(id: &str) -> Option<crate::migrate::ApplyFn> {
    match id {
        // Port of adoptSchema (migrations.ts): frozen v1 schema strings from the identity array.
        "0001_adopt_task_schema" => Some(|c: &Connection| {
            let arr: Vec<serde_json::Value> =
                serde_json::from_str(include_str!("../migrations/tasks-base/0001_adopt_task_schema.json"))?;
            let s = |i: usize| arr[i].as_str().unwrap_or_default();
            c.execute_batch(&format!("{}{}{}", s(0), s(1), s(2)))?;
            for col in arr[3].as_array().into_iter().flatten() {
                let (t, n, d) = (col[0].as_str().unwrap_or(""), col[1].as_str().unwrap_or(""), col[2].as_str().unwrap_or(""));
                if has_column(c, t, n)? {
                    continue;
                }
                c.execute_batch(&format!("ALTER TABLE {t} ADD COLUMN {n} {d}"))?;
                if t == "automations" && n == "scheduled_run_count" {
                    c.execute_batch("UPDATE automations SET scheduled_run_count=run_count")?;
                }
            }
            c.execute_batch(s(4))?;
            let dup: i64 = c.query_row(
                "SELECT count(*) FROM (SELECT 1 FROM off_peak_tasks WHERE session_id IS NOT NULL AND status NOT IN ('completed','failed','cancelled') GROUP BY workspace_key, session_id HAVING count(*)>1 LIMIT 1)",
                [], |r| r.get(0))?;
            if dup == 0 {
                c.execute_batch(s(5))?;
            }
            Ok(())
        }),
        // Port of importLegacyAutomationSelections (provider-selection-v2.ts).
        "0002_provider_selection" => Some(crate::legacy_selection::import_legacy_automation_selections),
        "0003_official_glm_selection" => Some(|c: &Connection| {
            let arr: Vec<serde_json::Value> =
                serde_json::from_str(include_str!("../migrations/tasks-base/0003_official_glm_selection.json"))?;
            let sql = arr[0].as_str().unwrap_or_default();
            if has_table(c, "automations")? && has_column(c, "automations", "model_selection")? {
                c.execute_batch(sql)?;
            }
            Ok(())
        }),
        "0004_project_execution_scopes" => Some(|c: &Connection| {
            for t in ["automations", "off_peak_tasks"] {
                for col in ["project_id", "host_id", "additional_directories"] {
                    if !has_column(c, t, col)? {
                        c.execute_batch(&format!("ALTER TABLE {t} ADD COLUMN {col} TEXT"))?;
                    }
                }
            }
            Ok(())
        }),
        "0006_task_group_admissions" => Some(|c: &Connection| {
            let arr: Vec<serde_json::Value> = serde_json::from_str(include_str!(
                "../migrations/tasks-base/0006_task_group_admissions.json"
            ))?;
            c.execute_batch(arr[0].as_str().unwrap_or_default())?;
            Ok(())
        }),
        "0004_controller_remote_identity" => Some(|c: &Connection| {
            let arr: Vec<serde_json::Value> = serde_json::from_str(include_str!(
                "../migrations/tasks-controller-remote/0004_controller_remote_identity.json"
            ))?;
            c.execute_batch(arr[0].as_str().unwrap_or_default())?;
            Ok(())
        }),
        "0005_source_server_workspace_schema" => Some(adopt_source_server),
        _ => None,
    }
}

/// Tasks base.
pub fn tasks_base() -> Vec<Migration> {
    build(TASKS_BASE, tasks_apply)
}
/// Tasks controller remote.
pub fn tasks_controller_remote() -> Vec<Migration> {
    build(TASKS_CONTROLLER_REMOTE, tasks_apply)
}
/// Tasks source server.
pub fn tasks_source_server() -> Vec<Migration> {
    build(TASKS_SOURCE_SERVER, tasks_apply)
}

// ---------------- project-storage (ledger schema_migration in the same file) ----------------
fn project_apply(id: &str) -> Option<crate::migrate::ApplyFn> {
    match id {
        // Fresh path: tables/columns/indexes reconciled to the frozen baseline. The one-time
        // `migrateProjects` seed (S1): see project_migration.rs.
        "0005_projects" => Some(|c: &Connection| {
            reconcile_except(
                c,
                TASKS_INDEX_BASELINE,
                &[
                    "tasks", "task_groups", "task_group_members", "task_group_view_node_orders",
                    "task_group_workspace_bootstraps", "automations", "off_peak_tasks", "hosts",
                    "projects", "project_roots", "remote_project_entries",
                ],
                &["idx_tasks_host_task"],
            )?;
            crate::project_migration::migrate_projects(c)
        }),
        // One-time correction of the unedited default container: nothing exists on a fresh DB.
        "0006_default_workspace_tasks" => Some(crate::project_migration::migrate_default_workspace_tasks),
        "0007_initial_workspace_order" => Some(|c: &Connection| {
            reconcile(c, TASKS_INDEX_BASELINE, &["projects", "remote_project_entries"])?;
            crate::project_migration::migrate_initial_workspace_order(c)
        }),
        "0008_task_archived_at" => Some(|c: &Connection| {
            if !has_column(c, "tasks", "archived_at")? {
                c.execute_batch("ALTER TABLE tasks ADD COLUMN archived_at INTEGER")?;
            }
            for l in crate::schema::TASKS_INDEX_0008.lines().filter(|l| l.starts_with("CREATE INDEX")) {
                c.execute_batch(&l.replacen("CREATE INDEX", "CREATE INDEX IF NOT EXISTS", 1))?;
            }
            Ok(())
        }),
        _ => None,
    }
}
/// Project storage.
pub fn project_storage() -> Vec<Migration> {
    build(PROJECT_STORAGE, project_apply)
}

// ---------------- source-server adoption (port of source-server-schema-v5.ts) ----------------
const SS_VERIFY: &str = include_str!("../migrations/tasks-source-server/part0.sql");
const SS_ALIAS: &str = include_str!("../migrations/tasks-source-server/part1.sql");
const SS_LEDGER_INDEX: &str = include_str!("../migrations/tasks-source-server/part2.sql");
const SS_STAGED: &str = include_str!("../migrations/tasks-source-server/part3.sql");
const SS_PUBLISH: &str = include_str!("../migrations/tasks-source-server/part4.sql");
const SS_ADD_GEN: &str = include_str!("../migrations/tasks-source-server/part5.sql");

fn adopt_source_server(db: &Connection) -> Result<()> {
    use crate::migrate::now_ms;
    db.execute_batch(SS_ALIAS)?;
    let version: Option<i64> = db
        .query_row(
            "SELECT version FROM workspace_migration_schema_version WHERE schema_name = 'workspace-migration'",
            [],
            |r| r.get(0),
        )
        .ok();
    if let Some(v) = version {
        if v > 3 {
            return Err(DataError::Unsupported(format!(
                "Unsupported newer Source Server migration schema version: {v}"
            )));
        }
    }
    if version == Some(3) {
        db.execute_batch(SS_LEDGER_INDEX)?;
        db.execute_batch(SS_VERIFY)?;
        return Ok(());
    }
    if version == Some(2) {
        if !has_column(db, "workspace_migration_ledger", "session_db_generation")? {
            db.execute_batch(SS_ADD_GEN)?;
        }
        db.execute(
            "UPDATE workspace_migration_schema_version SET version = 3, updated_at = ?1 WHERE schema_name = 'workspace-migration'",
            [now_ms()],
        )?;
        db.execute_batch(SS_LEDGER_INDEX)?;
        db.execute_batch(SS_VERIFY)?;
        return Ok(());
    }
    let ledger = has_table(db, "workspace_migration_ledger")?;
    let conflicts = has_table(db, "workspace_migration_conflicts")?;
    let l = |c: &str| has_column(db, "workspace_migration_ledger", c);
    let (has_phase, has_ab_at, has_ab_trig, has_ab_act, has_gen) = (
        l("phase")?, l("abandoned_at")?, l("abandoned_trigger")?, l("abandoned_activity_json")?,
        l("session_db_generation")?,
    );
    let cf = |c: &str| has_column(db, "workspace_migration_conflicts", c);
    let (c_kind, c_key, c_rel) = (cf("conflict_kind")?, cf("conflict_key")?, cf("relative_path")?);
    db.execute_batch(SS_STAGED)?;
    if ledger {
        let end = "WHEN status = 'failed' AND error IN ('workspace-task-identity-conflict', 'workspace-config-file-conflict') THEN NULL ELSE 'preflight' END";
        let phase = if has_phase {
            format!("CASE WHEN status = 'completed' THEN 'completed' WHEN phase IS NOT NULL THEN phase {end}")
        } else {
            format!("CASE WHEN status = 'completed' THEN 'completed' {end}")
        };
        let n = |b: bool, c: &str| if b { c.to_string() } else { "NULL".to_string() };
        db.execute_batch(&format!(
            "INSERT INTO workspace_migration_ledger_v2 (migration_id, path, canonical_key, variant_keys_json, status, phase, task_backup_path, session_backup_path, error, created_at, updated_at, abandoned_at, abandoned_trigger, abandoned_activity_json, session_db_generation) SELECT migration_id, path, canonical_key, variant_keys_json, status, {phase}, task_backup_path, session_backup_path, error, created_at, updated_at, {}, {}, {}, {} FROM workspace_migration_ledger",
            n(has_ab_at, "abandoned_at"), n(has_ab_trig, "abandoned_trigger"),
            n(has_ab_act, "abandoned_activity_json"), n(has_gen, "session_db_generation"),
        ))?;
    }
    if conflicts {
        db.execute_batch(&format!(
            "INSERT INTO workspace_migration_conflicts_v2 (migration_id, path, conflict_kind, conflict_key, task_id, relative_path, source_key, canonical_key, reason, created_at) SELECT migration_id, path, {}, {}, task_id, {}, source_key, canonical_key, reason, created_at FROM workspace_migration_conflicts",
            if c_kind { "conflict_kind" } else { "'task-identity'" },
            if c_key { "conflict_key" } else { "task_id" },
            if c_rel { "relative_path" } else { "NULL" },
        ))?;
        db.execute_batch("DROP TABLE workspace_migration_conflicts")?;
    }
    if ledger {
        db.execute_batch("DROP TABLE workspace_migration_ledger")?;
    }
    db.execute_batch(SS_PUBLISH)?;
    db.execute(
        "INSERT INTO workspace_migration_schema_version (schema_name, version, updated_at) VALUES ('workspace-migration', 3, ?1) ON CONFLICT(schema_name) DO UPDATE SET version = 3, updated_at = excluded.updated_at",
        [now_ms()],
    )?;
    db.execute_batch(SS_VERIFY)?;
    Ok(())
}
