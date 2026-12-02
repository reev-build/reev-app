// Lint policy for the port: see reev-services. TS-mirrored registry shapes.
#![allow(clippy::type_complexity)]

#![warn(missing_docs)]
//! reev-data: the Rust data layer of REEV (SQLite storage, frozen migration journals, task lists, projects).
//!
//! # Rules this crate keeps
//! * The CLI owns `db.sqlite` and its schema. Rust opens it read-only ([`db::open_cli_store_read_only`]).
//! * Journals in `defs` are frozen: no new migrations on the CLI and tasks databases.
//! * Rust-owned databases (FTS, snapshots) use [`rust_migrations::Migrator`], which refuses a database from a newer build.
//!
//! # Example: open the tasks index and run startup migrations
//! ```
//! use reev_data::db::{self, DataPaths};
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let dir = tempfile::tempdir()?;
//! let paths = DataPaths { data_base: dir.path().to_path_buf() };
//! let mut conn = db::open(&paths.tasks_index(), 5000)?;
//! let report = db::migrate_tasks_index(&mut conn, &paths.backup_dir(), false)?;
//! let _ = report.tasks_base;
//! # Ok(()) }
//! ```
//!
//! # Example: a Rust-owned database with its own migrations
//! ```
//! use reev_data::rust_migrations::{Migration, Migrator};
//! let list = [Migration { version: 1, name: "init", sql: "CREATE TABLE t(x)", step: None }];
//! let mut conn = rusqlite::Connection::open_in_memory().unwrap();
//! let rep = Migrator::new(&list).apply(&mut conn).unwrap();
//! assert_eq!(rep.to, 1);
//! // a second run is a no-op, and a newer database would be refused
//! assert!(Migrator::new(&list).apply(&mut conn).unwrap().applied.is_empty());
//! ```
//!
//! # Example: retention for a directory of backups
//! ```
//! use reev_data::retention::{prune_dir, Policy};
//! let dir = tempfile::tempdir().unwrap();
//! let r = prune_dir(dir.path(), &Policy::MIGRATION_BACKUPS, std::time::SystemTime::now()).unwrap();
//! assert!(r.removed.is_empty());
//! ```
//! reev-data: REEV data layer (slice S0). Zero new migrations; frozen ledgers are law.
pub mod backup;
pub mod db;
pub mod defs;
mod defs_gen;
pub mod error;
mod legacy_selection;
pub mod migrate;
pub mod identity;
pub mod schema;
pub mod taskgroups;
pub mod tasklist;
pub mod projects;
pub mod project_migration;
pub mod provider_config;
pub mod clistore;
pub mod compact;
pub mod rust_migrations;
pub mod retention;
pub mod gen_ui;
pub mod recall;
pub use error::{DataError, ErrorKind, Result};
