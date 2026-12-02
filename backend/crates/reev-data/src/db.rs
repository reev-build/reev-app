//! Connection discipline and startup entry points (spec sections 1 and 2.5).
use crate::defs;
use crate::error::Result;
use crate::migrate::{migrate, MigrateOptions, MigrateReport, CLI_JOURNAL, PROJECT_JOURNAL, TASKS_JOURNAL};
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// PRAGMAs copied from the Node build. Deliberately NO mmap_size (low-RAM phones).
pub fn apply_pragmas(conn: &Connection, busy_timeout_ms: u64) -> Result<()> {
    conn.busy_timeout(Duration::from_millis(busy_timeout_ms))?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    let _: String = conn.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "temp_store", "MEMORY")?;
    conn.pragma_update(None, "wal_autocheckpoint", 256)?;
    Ok(())
}

/// Open (creating parent directories) a read-write SQLite file with the standard PRAGMAs from [`apply_pragmas`].
///
/// `busy_timeout_ms` is how long a writer waits for the lock before failing with `SQLITE_BUSY`.
pub fn open(path: &Path, busy_timeout_ms: u64) -> Result<Connection> {
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p)?;
    }
    let c = Connection::open(path)?;
    apply_pragmas(&c, busy_timeout_ms)?;
    harden_private(path)?;
    Ok(c)
}

/// Restrict a Rust-owned store file (and its `-wal`/`-shm` sidecars when present) to 0600 and its parent
/// directory to 0700, so no other user on the device can read session content. No-op off Unix. Sidecar files
/// created later by SQLite inherit the directory's 0700 protection; call this again after checkpoints if the
/// main file must stay 0600 on its own.
pub fn harden_private(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Some(p) = path.parent() {
            if p.exists() {
                std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o700))?;
            }
        }
        for f in [path.to_path_buf(), path.with_extension("sqlite-wal"), path.with_extension("sqlite-shm")] {
            if f.exists() {
                std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600))?;
            }
        }
    }
    let _ = path;
    Ok(())
}

/// Read-only access to the CLI session store (Rust must not write db.sqlite before the CLI).
pub fn open_cli_store_read_only(path: &Path) -> Result<Connection> {
    let c = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    c.busy_timeout(Duration::from_millis(5000))?;
    c.pragma_update(None, "foreign_keys", "ON")?;
    Ok(c)
}

/// Where the data layer keeps its files under one base directory (the app's private storage).
///
/// ```
/// use reev_data::db::DataPaths;
/// let p = DataPaths { data_base: "/data/user/0/app/files".into() };
/// assert!(p.tasks_index().ends_with(".zcode/v2/tasks-index.sqlite"));
/// ```
pub struct DataPaths {
    /// Base directory; every other path is derived from it.
    pub data_base: PathBuf,
}
impl DataPaths {
    /// `{dataBase}/.zcode/v2/tasks-index.sqlite`
    pub fn tasks_index(&self) -> PathBuf {
        self.data_base.join(".zcode/v2/tasks-index.sqlite")
    }
    /// `{dataBase}/.zcode/cli/db/db.sqlite` (home-relative in Node: `~/.zcode/cli/db/db.sqlite`)
    pub fn cli_store(&self) -> PathBuf {
        self.data_base.join(".zcode/cli/db/db.sqlite")
    }
    /// `{dataBase}/.zcode/v2/recall.sqlite`: Rust-owned store behind the engine's `Recall` tool.
    pub fn recall_store(&self) -> PathBuf {
        self.data_base.join(".zcode/v2/recall.sqlite")
    }
    /// Backup dir.
    pub fn backup_dir(&self) -> PathBuf {
        self.data_base.join(".zcode/backup")
    }
}

/// What [`migrate_tasks_index`] did for each migration scope (one report per scope that ran).
#[derive(Default, Debug)]
pub struct StartupReport {
    /// Report for the tasks base scope.
    pub tasks_base: MigrateReport,
    /// Report for the controller-remote scope, if it was requested.
    pub controller_remote: Option<MigrateReport>,
    /// Report for the source-server scope, if it was requested.
    pub source_server: Option<MigrateReport>,
    /// Report for the project-storage scope.
    pub project_storage: MigrateReport,
}

/// Host-storage startup for tasks-index.sqlite: tasks base scope, then project-storage.
/// Controller-remote and source-server scopes run lazily in Node; request them explicitly.
pub fn migrate_tasks_index(
    conn: &mut Connection,
    backup_dir: &Path,
    with_lazy_scopes: bool,
) -> Result<StartupReport> {
    // Pure migrator (matches the Node golden fixtures, which never run reconcileLegacy).
    migrate_tasks_index_inner(conn, backup_dir, with_lazy_scopes, std::rc::Rc::new(Default::default()), false)
}

/// Same as `migrate_tasks_index` with the project migration context (owner host, legacy settings, clock)
/// and the per-startup `reconcileLegacy` handoff that Node runs right after `projectStorage.migrate`.
pub fn migrate_tasks_index_with(
    conn: &mut Connection,
    backup_dir: &Path,
    with_lazy_scopes: bool,
    ctx: std::rc::Rc<crate::project_migration::ProjectMigrationContext>,
) -> Result<StartupReport> {
    migrate_tasks_index_inner(conn, backup_dir, with_lazy_scopes, ctx, true)
}

fn migrate_tasks_index_inner(
    conn: &mut Connection,
    backup_dir: &Path,
    with_lazy_scopes: bool,
    ctx: std::rc::Rc<crate::project_migration::ProjectMigrationContext>,
    legacy: bool,
) -> Result<StartupReport> {
    let dirs = vec![backup_dir.to_path_buf()];
    let mut r = StartupReport::default();
    let o = |n: &'static str, p: &'static str| MigrateOptions::new(n, p, dirs.clone());
    r.tasks_base = migrate(conn, &TASKS_JOURNAL, &defs::tasks_base(), &o("tasks_schema", "tasks_schema"))?;
    if with_lazy_scopes {
        r.controller_remote =
            Some(migrate(conn, &TASKS_JOURNAL, &defs::tasks_controller_remote(), &o("tasks_schema", "tasks_schema"))?);
        r.source_server =
            Some(migrate(conn, &TASKS_JOURNAL, &defs::tasks_source_server(), &o("tasks_schema", "tasks_schema"))?);
    }
    let host = ctx.host_id.clone();
    r.project_storage = crate::project_migration::with_context(ctx, || migrate(conn, &PROJECT_JOURNAL, &defs::project_storage(), &o("tasks_index", "tasks_index")))?;
    if legacy {
        crate::project_migration::reconcile_legacy(conn, host.as_deref())?;
    }
    Ok(r)
}

/// `storage-migrate` equivalent for db.sqlite (CLI store): applies the frozen CLI journal and writes a
/// backup into `backup_dir` before any change. Only the CLI should call this on the real CLI database.
pub fn migrate_cli_store(conn: &mut Connection, backup_dir: &Path) -> Result<MigrateReport> {
    let o = MigrateOptions::new("cli", "cli", vec![backup_dir.to_path_buf()]);
    migrate(conn, &CLI_JOURNAL, &defs::cli_store(), &o)
}
