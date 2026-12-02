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
pub mod rust_migrations;
pub use error::{DataError, ErrorKind, Result};
