//! Gen-ui widget state records (shared/gen-ui contract + services gen-ui/stateStorage.ts):
//! one row per (scope key, widget path), newest-first listing, newest-100 eviction done by the
//! caller via `retain_records`. The scope key and state key are computed by reev-services
//! (build_gen_ui_scope_key); this crate owns persistence only.

use crate::db;
use crate::error::{DataError, Result};
use rusqlite::{params, Connection};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// `genUiStateRecords` table.
pub struct GenUiStore {
    path: PathBuf,
    conn: Mutex<Connection>,
}

impl GenUiStore {
    /// Open (and create if needed) the gen-ui records database at `path`.
    pub fn open(path: &Path) -> Result<Self> {
        let conn = db::open(path, 5_000)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS gen_ui_records(
                scope_key TEXT NOT NULL,
                path TEXT NOT NULL,
                target_json TEXT NOT NULL,
                state_json TEXT NOT NULL,
                updated_at REAL NOT NULL,
                PRIMARY KEY(scope_key, path)
            );",
        )?;
        Ok(Self { path: path.to_path_buf(), conn: Mutex::new(conn) })
    }

    /// Root directory the store was opened at.
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn row_to_record(scope_key: &str, path: &str, target_json: &str, state_json: &str, updated_at: f64) -> Result<Value> {
        let target: Value = serde_json::from_str(target_json)
            .map_err(|e| DataError::Rule(format!("gen-ui record {scope_key}/{path} target: {e}")))?;
        let state: Value = serde_json::from_str(state_json)
            .map_err(|e| DataError::Rule(format!("gen-ui record {scope_key}/{path} state: {e}")))?;
        Ok(serde_json::json!({"path": path, "target": target, "state": state, "updatedAt": updated_at}))
    }

    /// All records for a scope (unordered; the service sorts newest-first).
    pub fn list_records(&self, scope_key: &str) -> Result<Vec<Value>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = conn.prepare("SELECT path, target_json, state_json, updated_at FROM gen_ui_records WHERE scope_key=?")?;
        let rows = stmt
            .query_map(params![scope_key], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, f64>(3)?))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        rows.into_iter().map(|(p, t, s, u)| Self::row_to_record(scope_key, &p, &t, &s, u)).collect()
    }

    /// Read one scope/path record, or None when absent.
    pub fn read_record(&self, scope_key: &str, path: &str) -> Result<Option<Value>> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let row = conn
            .query_row(
                "SELECT target_json, state_json, updated_at FROM gen_ui_records WHERE scope_key=? AND path=?",
                params![scope_key, path],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, f64>(2)?)),
            )
            .optional()?;
        row.map(|(t, s, u)| Self::row_to_record(scope_key, path, &t, &s, u)).transpose()
    }

    /// Insert or replace one record (the service supplies target/state/updatedAt).
    pub fn write_record(&self, scope_key: &str, target: &Value, state: &Value, updated_at: f64) -> Result<()> {
        let path = target
            .get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| DataError::Rule("gen-ui target must carry a path".to_string()))?;
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "INSERT INTO gen_ui_records(scope_key,path,target_json,state_json,updated_at) VALUES(?,?,?,?,?)
             ON CONFLICT(scope_key,path) DO UPDATE SET target_json=excluded.target_json,state_json=excluded.state_json,updated_at=excluded.updated_at",
            params![scope_key, path, serde_json::to_string(target)?, serde_json::to_string(state)?, updated_at],
        )?;
        Ok(())
    }

    /// Evict every record of the scope whose path is not in `keep_paths` (newest-100 cap lives
    /// in the service; this is the delete primitive).
    pub fn retain_records(&self, scope_key: &str, keep_paths: &[String]) -> Result<()> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        if keep_paths.is_empty() {
            conn.execute("DELETE FROM gen_ui_records WHERE scope_key=?", params![scope_key])?;
            return Ok(());
        }
        let marks = std::iter::repeat_n("?", keep_paths.len()).collect::<Vec<_>>().join(",");
        let sql = format!("DELETE FROM gen_ui_records WHERE scope_key=? AND path NOT IN ({marks})");
        let mut stmt = conn.prepare(&sql)?;
        let mut bind: Vec<Box<dyn rusqlite::types::ToSql>> = vec![Box::new(scope_key.to_string())];
        for p in keep_paths {
            bind.push(Box::new(p.clone()));
        }
        stmt.execute(rusqlite::params_from_iter(bind.iter().map(|b| b.as_ref())))?;
        Ok(())
    }
}

use rusqlite::OptionalExtension;
