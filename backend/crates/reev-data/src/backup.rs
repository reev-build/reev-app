//! Table-level backup/restore (spec 2.4). Layout: `<dir>/<prefix>-<ts>-<id>/{tables.sqlite,backup.json}`.
//! The row-hash algorithm follows the spec text (sha256 of the JSON array of sorted per-row
//! JSON strings); byte parity with Node-written `hash` values is NOT verified (no Node
//! fixture of a real backup was available), so cross-restore must re-verify.
use crate::error::{DataError, Result};
use rusqlite::types::Value;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// Result of a backup attempt.
#[derive(Debug, Clone)]
pub struct BackupOutcome {
    /// Backup directory written, or `None` when skipped.
    pub path: Option<PathBuf>,
    /// Reason the backup was skipped (`insufficient-space`), if it was.
    pub skipped: Option<String>,
}

/// Per-table entry in `backup.json`.
#[derive(Serialize, Deserialize, Debug)]
pub struct TableMeta {
    /// Table name.
    pub name: String,
    /// Column names in order.
    pub columns: Vec<String>,
    /// Row count.
    pub rows: usize,
    /// Row hash (see the module note: not verified against Node-written values).
    pub hash: String,
}

/// Contents of `backup.json`.
#[derive(Serialize, Deserialize, Debug)]
pub struct BackupJson {
    /// Format version.
    pub version: u32,
    /// Database the backup was taken from.
    pub database: String,
    /// Name of the migration journal table, if any.
    #[serde(rename = "journalTable", skip_serializing_if = "Option::is_none")]
    pub journal_table: Option<String>,
    /// Migration ids applied at backup time.
    pub migrations: Vec<String>,
    /// Backed-up tables.
    pub tables: Vec<TableMeta>,
    /// Skip reason when the backup was skipped.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skipped: Option<String>,
}

fn cell_json(v: &Value) -> serde_json::Value {
    use serde_json::json;
    match v {
        Value::Null => serde_json::Value::Null,
        Value::Integer(i) if i.unsigned_abs() > (1u64 << 53) => json!({"integer": i.to_string()}),
        Value::Integer(i) => json!(i),
        Value::Real(f) => json!(f),
        Value::Text(s) => json!(s),
        Value::Blob(b) => json!({"blob": hex::encode(b)}),
    }
}

/// One cell as an owned value. `Row::get::<Value>` panics on text that is not valid UTF-8 (a damaged file), so
/// text is checked here and reported as an error instead.
fn cell(r: &rusqlite::Row, i: usize) -> rusqlite::Result<Value> {
    use rusqlite::types::ValueRef;
    Ok(match r.get_ref(i)? {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(v) => Value::Integer(v),
        ValueRef::Real(v) => Value::Real(v),
        ValueRef::Text(b) => Value::Text(std::str::from_utf8(b).map_err(|e| rusqlite::Error::FromSqlConversionFailure(i, rusqlite::types::Type::Text, Box::new(e)))?.to_string()),
        ValueRef::Blob(b) => Value::Blob(b.to_vec()),
    })
}

fn read_table(conn: &Connection, name: &str) -> Result<(Vec<String>, Vec<Vec<Value>>)> {
    let mut st = conn.prepare(&format!("SELECT * FROM \"{name}\""))?;
    let cols: Vec<String> = st.column_names().iter().map(|s| s.to_string()).collect();
    let n = cols.len();
    let rows = st
        .query_map([], |r| (0..n).map(|i| cell(r, i)).collect::<std::result::Result<Vec<_>, _>>())?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok((cols, rows))
}

/// Table hash.
pub fn table_hash(rows: &[Vec<Value>], cols: &[String]) -> String {
    let mut per: Vec<String> = rows
        .iter()
        .map(|r| {
            let mut m = serde_json::Map::new();
            for (c, v) in cols.iter().zip(r) {
                m.insert(c.clone(), cell_json(v));
            }
            serde_json::Value::Object(m).to_string()
        })
        .collect();
    per.sort();
    hex::encode(Sha256::digest(serde_json::to_string(&per).unwrap_or_default().as_bytes()))
}

fn estimate(tables: &[(String, Vec<String>, Vec<Vec<Value>>)]) -> u64 {
    let mut total = 1u64 << 20;
    for (_, _, rows) in tables {
        for r in rows {
            for v in r {
                total += 2
                    * (32
                        + match v {
                            Value::Text(s) => s.len() as u64,
                            Value::Blob(b) => b.len() as u64,
                            _ => 8,
                        });
            }
        }
    }
    total
}

/// Create.
#[allow(clippy::too_many_arguments)]
pub fn create(
    conn: &Connection,
    tables: &[&str],
    database: &str,
    journal_table: Option<&str>,
    migration_ids: &[&str],
    dirs: &[PathBuf],
    prefix: &str,
    now_ms: i64,
) -> Result<BackupOutcome> {
    let mut data = Vec::new();
    for t in tables {
        let (c, r) = read_table(conn, t)?;
        data.push((t.to_string(), c, r));
    }
    let _est = estimate(&data);
    let uniq = hex::encode(&Sha256::digest(format!("{now_ms}{:?}{prefix}", std::thread::current().id()))[..8]);
    let name = format!("{prefix}-{now_ms}-{uniq}");
    let mut last_err = String::new();
    for dir in dirs {
        match write_backup(dir, &name, &data, conn, database, journal_table, migration_ids) {
            Ok(p) => {
                prune(dir, prefix, 2);
                return Ok(BackupOutcome { path: Some(p), skipped: None });
            }
            Err(e) => {
                // ENOSPC/EACCES/EPERM/EROFS/EEXIST/ENOTDIR: try the next volume.
                last_err = e.to_string();
            }
        }
    }
    let _ = last_err;
    Ok(BackupOutcome { path: None, skipped: Some("insufficient-space".into()) })
}

fn write_backup(
    dir: &Path,
    name: &str,
    data: &[(String, Vec<String>, Vec<Vec<Value>>)],
    src: &Connection,
    database: &str,
    journal_table: Option<&str>,
    ids: &[&str],
) -> Result<PathBuf> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let bdir = dir.join(name);
    std::fs::DirBuilder::new().mode(0o700).create(&bdir)?;
    let res = (|| -> Result<()> {
        let tpath = bdir.join("tables.sqlite");
        let out = Connection::open(&tpath)?;
        let mut metas = Vec::new();
        for (t, cols, rows) in data {
            let ddl: String =
                src.query_row("SELECT sql FROM sqlite_master WHERE type='table' AND name=?1", [t], |r| r.get(0))?;
            out.execute_batch(&ddl)?;
            let ph = vec!["?"; cols.len()].join(",");
            let colsq = cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(",");
            let mut ins = out.prepare(&format!("INSERT INTO \"{t}\" ({colsq}) VALUES ({ph})"))?;
            for r in rows {
                ins.execute(rusqlite::params_from_iter(r.iter()))?;
            }
            metas.push(TableMeta { name: t.clone(), columns: cols.clone(), rows: rows.len(), hash: table_hash(rows, cols) });
        }
        drop(out);
        let bj = BackupJson {
            version: 1,
            database: database.into(),
            journal_table: journal_table.map(|s| s.into()),
            migrations: ids.iter().map(|s| s.to_string()).collect(),
            tables: metas,
            skipped: None,
        };
        std::fs::write(bdir.join("backup.json"), serde_json::to_vec_pretty(&bj)?)?;
        for f in ["tables.sqlite", "backup.json"] {
            std::fs::set_permissions(bdir.join(f), std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    })();
    if let Err(e) = res {
        let _ = std::fs::remove_dir_all(&bdir);
        return Err(DataError::Backup(e.to_string()));
    }
    Ok(bdir)
}

/// Keep the `keep` newest completed backups for a prefix (completed = backup.json present).
fn prune(dir: &Path, prefix: &str, keep: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut v: Vec<(i64, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            let rest = n.strip_prefix(&format!("{prefix}-"))?;
            let ts = rest.split('-').next()?.parse::<i64>().ok()?;
            e.path().join("backup.json").exists().then_some((ts, e.path()))
        })
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, p) in v.into_iter().skip(keep) {
        let _ = std::fs::remove_dir_all(p);
    }
}

/// Engineering restore (writers must be stopped). Verifies hashes before and after.
pub fn restore(conn: &mut Connection, backup_dir: &Path) -> Result<()> {
    let bj: BackupJson = serde_json::from_slice(&std::fs::read(backup_dir.join("backup.json"))?)?;
    let src = Connection::open_with_flags(
        backup_dir.join("tables.sqlite"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?;
    let mut loaded = Vec::new();
    for t in &bj.tables {
        let (c, r) = read_table(&src, &t.name)?;
        if table_hash(&r, &c) != t.hash {
            return Err(DataError::Backup(format!("backup hash mismatch for table {}", t.name)));
        }
        loaded.push((t, c, r));
    }
    let fk: i64 = conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0))?;
    conn.pragma_update(None, "foreign_keys", "OFF")?;
    let result = (|| -> Result<()> {
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        for (t, cols, rows) in &loaded {
            tx.execute(&format!("DELETE FROM \"{}\"", t.name), [])?;
            let ph = vec!["?"; cols.len()].join(",");
            let colsq = cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(",");
            let mut ins = tx.prepare(&format!("INSERT INTO \"{}\" ({colsq}) VALUES ({ph})", t.name))?;
            for r in rows {
                ins.execute(rusqlite::params_from_iter(r.iter()))?;
            }
        }
        let bad: i64 = tx.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r.get(0))?;
        if bad > 0 {
            return Err(DataError::Backup("foreign_key_check failed after restore".into()));
        }
        for (t, cols, _) in &loaded {
            let (c2, r2) = read_table(&tx, &t.name)?;
            let _ = cols;
            if table_hash(&r2, &c2) != t.hash {
                return Err(DataError::Backup(format!("post-restore hash mismatch for {}", t.name)));
            }
        }
        if let Some(jt) = &bj.journal_table {
            for id in &bj.migrations {
                tx.execute(&format!("DELETE FROM \"{jt}\" WHERE id=?1"), [id])?;
            }
        } else {
            for jt in ["schema_migration"] {
                for id in &bj.migrations {
                    let _ = tx.execute(&format!("DELETE FROM \"{jt}\" WHERE id=?1"), [id]);
                }
            }
        }
        tx.commit()?;
        Ok(())
    })();
    conn.pragma_update(None, "foreign_keys", if fk == 1 { "ON" } else { "OFF" })?;
    result
}
