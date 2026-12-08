//! The engine seam: one trait per engine, one pack per database.
//!
//! Design: `/downloads/2p-db-interface.md`. This file is slice one of it, and slice one is a FACADE, in
//! exactly that word. `open` is a check, not an open: the connection is still owned by
//! `DbProfileService`, whose pool holds `tiberius::Client<Compat<TcpStream>>`
//! (`db_profile.rs:973`), and every call here borrows that pool. Nothing about the runtime changes in
//! this slice, which is the point - a red CI here means the seam is wrong, not that the feature is.
//!
//! The consequence to keep in front of the next reader: **`SqliteDriver` will be the first driver that
//! actually owns a connection**, so it is the first real test of this trait's shape. If `open`, `Conn`
//! and `run` do not hold up when a driver has to own a file handle, the trait changes then, not later,
//! and this file is where that change lands.
//!
//! Two things deliberately absent until a second driver exists, because inventing them now would be a
//! guess dressed as an interface: a typed row model (the facade returns the service's own JSON) and
//! parameter binding (`run_params` refuses with a named reason rather than pretending).

use std::sync::Arc;

use serde_json::Value;

use crate::db_profile::DbProfileService;

/// The engines the seam is meant to cover, in the order the interface page commits to building them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    Sqlite,
    Postgres,
    MySql,
    Mssql,
}

impl Engine {
    pub fn as_str(self) -> &'static str {
        match self {
            Engine::Sqlite => "sqlite",
            Engine::Postgres => "postgres",
            Engine::MySql => "mysql",
            Engine::Mssql => "mssql",
        }
    }

    pub fn parse(s: &str) -> Option<Engine> {
        match s.trim().to_ascii_lowercase().as_str() {
            "sqlite" => Some(Engine::Sqlite),
            "postgres" | "postgresql" => Some(Engine::Postgres),
            "mysql" | "mariadb" => Some(Engine::MySql),
            "mssql" | "sqlserver" => Some(Engine::Mssql),
            _ => None,
        }
    }
}

/// What a write attempt meets on this engine. The prompt's connection line states this rather than
/// claiming a guarantee we do not have: MSSQL is the one engine where a write can still execute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadOnly {
    /// The server rejects writes inside the read-only transaction.
    Server,
    /// The connection itself is read-only (a file handle, a session flag).
    Connection,
    /// Writes execute and are rolled back afterwards. Weaker than it sounds, and the honest answer for MSSQL.
    Rollback,
    /// Nothing is enforced.
    None,
}

/// How much of the catalog an engine can describe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogDepth {
    Full,
    Basic,
    None,
}

/// How much of the foreign-key graph an engine can see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FkDepth {
    Full,
    /// Only keys the schema declares. SQLite files often declare none, which is a sentence the tools
    /// must say out loud rather than an empty result that looks like "nothing found".
    Declared,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caps {
    pub catalogs: CatalogDepth,
    pub fk_graph: FkDepth,
    pub dictionary: bool,
    pub explain: bool,
}

/// One bound parameter. Unused by the facade, defined here so the shape is reviewable in one place.
#[derive(Debug, Clone, PartialEq)]
pub enum Param {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Null,
}

/// Per-call caps: the reference's row and size limits plus a deadline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub max_rows: usize,
    pub max_bytes: usize,
    pub timeout: std::time::Duration,
}

impl Default for Limits {
    fn default() -> Self {
        // The reference's caps for a model-facing query (packages/server/src/dbQueryService.ts:322-337).
        Self { max_rows: 500, max_bytes: 1 << 20, timeout: std::time::Duration::from_secs(30) }
    }
}

/// The one error type the seam reports. `Unsupported` exists so a tool can say why instead of
/// returning an empty list: a capability a driver does not have is a sentence, never a zero-row result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DbError {
    /// No usable profile, or a profile whose connection is not open.
    NotConnected,
    /// The engine or the read-only guard refused the statement, with the code the caller acts on.
    Refused { code: String, message: String },
    /// The connection failed or broke mid-query.
    Transport(String),
    /// This driver cannot do that, and says so.
    Unsupported(String),
}

impl std::fmt::Display for DbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DbError::NotConnected => write!(f, "no open database connection"),
            DbError::Refused { code, message } => write!(f, "{code}: {message}"),
            DbError::Transport(m) => write!(f, "transport: {m}"),
            DbError::Unsupported(m) => write!(f, "unsupported: {m}"),
        }
    }
}

impl std::error::Error for DbError {}

/// A live connection, as far as the caller is concerned. In this slice it is a token: the service owns
/// the socket, so holding one only proves the profile was openable. `SqliteDriver` gives it real
/// contents (an owned file handle), which is where the trait is actually tested.
#[derive(Debug)]
pub struct Conn(());

/// One per engine. Transport, catalogs and dialect only; no business meaning (that is `DomainPack`).
pub trait DbDriver: Send + Sync {
    fn engine(&self) -> Engine;
    fn caps(&self) -> Caps;
    fn readonly_guarantee(&self) -> ReadOnly;
    /// FACADE (slice one): a check, not an open. Fails when there is no usable profile.
    fn open(&self, profile: &Value) -> Result<Conn, DbError>;
    /// One statement. Returns the engine's result as the service already shapes it.
    fn run(&self, conn: &mut Conn, sql: &str, limits: Limits) -> Result<Value, DbError>;
    /// Bound parameters, where the engine and this driver support them.
    fn run_params(&self, conn: &mut Conn, sql: &str, params: &[Param], limits: Limits) -> Result<Value, DbError>;
    /// Tables, columns, types, nullability, primary keys.
    fn schema(&self, conn: &mut Conn) -> Result<Value, DbError>;
}

/// MSSQL behind the seam. It owns nothing: every call is the existing service method, so this adapter
/// cannot drift from the behaviour the build already has.
pub struct MssqlDriver {
    svc: Arc<DbProfileService>,
}

impl MssqlDriver {
    pub fn new(svc: Arc<DbProfileService>) -> Self {
        Self { svc }
    }

    fn refused(e: (String, String)) -> DbError {
        DbError::Refused { code: e.0, message: e.1 }
    }
}

impl DbDriver for MssqlDriver {
    fn engine(&self) -> Engine {
        Engine::Mssql
    }

    fn caps(&self) -> Caps {
        Caps { catalogs: CatalogDepth::Full, fk_graph: FkDepth::Full, dictionary: true, explain: true }
    }

    fn readonly_guarantee(&self) -> ReadOnly {
        // No read-only transaction exists on MSSQL; the tree wraps every query in BEGIN/ROLLBACK and the
        // real guarantee is the login's grants. Saying `Rollback` here is the honest answer, and the
        // prompt's connection line says the same in words.
        ReadOnly::Rollback
    }

    fn open(&self, _profile: &Value) -> Result<Conn, DbError> {
        if self.svc.db_available() {
            Ok(Conn(()))
        } else {
            Err(DbError::NotConnected)
        }
    }

    fn run(&self, _conn: &mut Conn, sql: &str, _limits: Limits) -> Result<Value, DbError> {
        // The read-only guard and the reference caps live inside the service (db_profile.rs:718), so the
        // facade cannot bypass them by accident: there is no other path to the pool from here.
        self.svc.query(sql).map_err(Self::refused)
    }

    fn run_params(&self, _conn: &mut Conn, _sql: &str, _params: &[Param], _limits: Limits) -> Result<Value, DbError> {
        Err(DbError::Unsupported(
            "parameter binding is not exposed by the current service; slice one cannot bind".into(),
        ))
    }

    fn schema(&self, _conn: &mut Conn) -> Result<Value, DbError> {
        self.svc.schema(None).map_err(Self::refused)
    }
}

/// What makes the domain tools mean something on a particular database. One per database, not per
/// engine: the engine is pluggable, the business meaning is configured.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DomainPack {
    pub entity_types: Vec<EntityType>,
    pub status: Option<StatusSpec>,
    pub dictionary: Option<DictSpec>,
    pub rules: Option<RulesSpec>,
}

impl DomainPack {
    pub fn empty() -> Self {
        Self::default()
    }

    /// True when the pack knows nothing: the domain tools then answer with a sentence, not an empty list.
    pub fn is_empty(&self) -> bool {
        self.entity_types.is_empty() && self.status.is_none() && self.dictionary.is_none() && self.rules.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityType {
    pub name: String,
    pub table: String,
    pub id_column: String,
    pub display_column: Option<String>,
    /// Columns that identify a row to a person (name, number), for lookup and search.
    pub identifying_columns: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusSpec {
    pub history_table: String,
    /// The predicate that selects the row's current state.
    pub active_predicate: String,
    /// Status code to label.
    pub labels: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DictSpec {
    pub column: String,
    pub label_table: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RulesSpec {
    pub table: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_names_round_trip() {
        for e in [Engine::Sqlite, Engine::Postgres, Engine::MySql, Engine::Mssql] {
            assert_eq!(Engine::parse(e.as_str()), Some(e), "{} did not parse back", e.as_str());
        }
        assert_eq!(Engine::parse("postgresql"), Some(Engine::Postgres));
        assert_eq!(Engine::parse("SQLServer"), Some(Engine::Mssql));
        assert_eq!(Engine::parse("oracle"), None);
    }

    #[test]
    fn an_empty_pack_is_empty_so_the_domain_tools_can_say_so() {
        assert!(DomainPack::empty().is_empty());
        let mut p = DomainPack::empty();
        p.rules = Some(RulesSpec { table: "Meta.BusinessRules".into() });
        assert!(!p.is_empty());
    }

    fn temp_service(dir: &std::path::Path) -> Arc<DbProfileService> {
        let creds = Arc::new(crate::credential::CredentialService::new(
            dir.join("credentials.json"),
            crate::cipher::Cipher::from_secret("test-key"),
        ));
        Arc::new(DbProfileService::new(dir.to_path_buf(), creds))
    }

    /// The facade's whole behaviour: it reports what MSSQL can actually do, and it refuses to hand out a
    /// connection when no profile is configured. A different failure would mean the seam is claiming a
    /// guarantee (a read-only level, a capability) that the engine does not have.
    #[test]
    fn the_facade_reports_mssql_and_refuses_without_a_profile() {
        let t = tempfile::tempdir().unwrap();
        let d = MssqlDriver::new(temp_service(t.path()));
        assert_eq!(d.engine(), Engine::Mssql);
        assert_eq!(d.readonly_guarantee(), ReadOnly::Rollback);
        assert_eq!(d.caps(), Caps { catalogs: CatalogDepth::Full, fk_graph: FkDepth::Full, dictionary: true, explain: true });
        // No profile saved in this temp dir: open is a check and it fails.
        assert_eq!(d.open(&serde_json::json!({})).unwrap_err(), DbError::NotConnected);
        // And the one capability the facade does not have is named, not faked.
        let mut c = Conn(());
        let e = d.run_params(&mut c, "SELECT 1", &[], Limits::default()).unwrap_err();
        assert!(matches!(e, DbError::Unsupported(_)), "expected Unsupported, got {e:?}");
    }
}
