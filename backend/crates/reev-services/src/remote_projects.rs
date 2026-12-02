//! Remote-projects service (channel `remote-projects`): local SQLite is the sole authority for
//! which remote projects the user added. Port of `packages/services/src/remote-projects/`.
//!
//! Entry CRUD only; no session index, messages, or pending ops. Remote project CRUD stays on the
//! remote project service. Connection runtime state and credentials stay with the connection
//! manager, so `connectHost` reports `remote-project.connector-unavailable` until a connector
//! port is wired. All mutations run in a single immediate transaction and call the injected
//! `after_change` (the assembly layer broadcasts `state:projects`).

use crate::error::{ServiceError, ServiceResult};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::{Map, Value, json};
use std::path::Path;
use std::sync::Mutex;

pub const CHANNEL: &str = "remote-projects";
pub const COMMANDS: &[&str] = &[
    "readDirectory",
    "connectHost",
    "saveHost",
    "bindHost",
    "removeHost",
    "addEntry",
    "refreshEntry",
    "removeEntry",
];

const HOST_LIMIT: i64 = 20;
const LEGACY_SINGLE_ROOT_PROJECT_PREFIX: &str = "legacy-single-root:";
const ASSET_INSTALL_MODES: [&str; 2] = ["local-download-upload", "remote-download"];

fn perr<T>(code: &str) -> ServiceResult<T> {
    Err(ServiceError::Project(code.to_string()))
}
fn inv<T>(msg: impl Into<String>) -> ServiceResult<T> {
    Err(ServiceError::Invalid(msg.into()))
}
fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
fn uuid4() -> String {
    let mut b = [0u8; 16];
    rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

// ---------- validation (zod parity: validation.ts) ----------

fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{FEFF}')
}
/// z.string().trim().min(1): returns the trimmed value.
fn text_field(obj: &Map<String, Value>, key: &str, required: bool) -> ServiceResult<Option<String>> {
    match obj.get(key) {
        None | Some(Value::Null) => {
            if required {
                inv(format!("{key} required"))
            } else {
                Ok(None)
            }
        }
        Some(Value::String(s)) => {
            let t = js_trim(s);
            if t.is_empty() {
                inv(format!("{key} must be non-empty"))
            } else {
                Ok(Some(t.to_string()))
            }
        }
        _ => inv(format!("{key} must be a string")),
    }
}
fn strict_keys(obj: &Map<String, Value>, allowed: &[&str]) -> ServiceResult<()> {
    for k in obj.keys() {
        if !allowed.contains(&k.as_str()) {
            return inv(format!("unrecognized key {k}"));
        }
    }
    Ok(())
}
fn int_field(obj: &Map<String, Value>, key: &str, min: i64, max: i64) -> ServiceResult<Option<i64>> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let n = match v {
                Value::Number(n) => n
                    .as_i64()
                    .or_else(|| n.as_f64().filter(|f| f.fract() == 0.0 && f.is_finite()).map(|f| f as i64)),
                _ => None,
            };
            match n {
                Some(n) if n >= min && n <= max => Ok(Some(n)),
                _ => inv(format!("{key} must be an integer in {min}..={max}")),
            }
        }
    }
}
/// Minimal WHATWG-URL check for z.url(): scheme://authority.
fn is_valid_url(s: &str) -> bool {
    let Some(colon) = s.find(':') else { return false };
    let scheme = &s[..colon];
    let mut chars = scheme.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => {}
        _ => return false,
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
        return false;
    }
    let rest = &s[colon + 1..];
    rest.starts_with("//") && rest.len() > 2
}

/// targetSchema: discriminated union on `kind`, strict, trimmed strings. Returns the normalized
/// (trimmed) value exactly as zod's parse result would be stored.
pub fn validate_target(input: &Value) -> ServiceResult<Value> {
    let obj = input.as_object().ok_or_else(|| ServiceError::Invalid("target must be an object".into()))?;
    let kind = match obj.get("kind") {
        Some(Value::String(s)) => s.clone(),
        _ => return inv("target.kind required"),
    };
    let mut out = Map::new();
    out.insert("kind".into(), Value::String(kind.clone()));
    match kind.as_str() {
        "ssh" => {
            strict_keys(
                obj,
                &[
                    "kind",
                    "host",
                    "username",
                    "port",
                    "sshConfigAlias",
                    "privateKeyPath",
                    "passwordCredentialKey",
                    "privateKeyPassphraseCredentialKey",
                    "assetInstallMode",
                    "resourcePackages",
                ],
            )?;
            for k in ["host", "username"] {
                out.insert(k.into(), Value::String(text_field(obj, k, true)?.unwrap()));
            }
            if let Some(p) = int_field(obj, "port", 1, 65535)? {
                out.insert("port".into(), Value::Number(p.into()));
            }
            for k in [
                "sshConfigAlias",
                "privateKeyPath",
                "passwordCredentialKey",
                "privateKeyPassphraseCredentialKey",
            ] {
                if let Some(v) = text_field(obj, k, false)? {
                    out.insert(k.into(), Value::String(v));
                }
            }
            if let Some(v) = obj.get("assetInstallMode") {
                match v {
                    Value::String(s) if ASSET_INSTALL_MODES.contains(&s.as_str()) => {
                        out.insert("assetInstallMode".into(), v.clone());
                    }
                    _ => return inv("assetInstallMode invalid"),
                }
            }
            if let Some(v) = obj.get("resourcePackages") {
                let rp = v.as_object().ok_or_else(|| ServiceError::Invalid("resourcePackages must be an object".into()))?;
                strict_keys(rp, &["selectedPackageIds"])?;
                let mut pkg = Map::new();
                if let Some(ids) = rp.get("selectedPackageIds") {
                    let arr = ids.as_array().ok_or_else(|| ServiceError::Invalid("selectedPackageIds must be an array".into()))?;
                    if !arr.iter().all(|x| x.is_string()) {
                        return inv("selectedPackageIds must be strings");
                    }
                    pkg.insert("selectedPackageIds".into(), ids.clone());
                }
                out.insert("resourcePackages".into(), Value::Object(pkg));
            }
        }
        "wsl" => {
            strict_keys(obj, &["kind", "distro", "user"])?;
            for k in ["distro", "user"] {
                if let Some(v) = text_field(obj, k, false)? {
                    out.insert(k.into(), Value::String(v));
                }
            }
        }
        "docker" => {
            strict_keys(obj, &["kind", "container"])?;
            out.insert("container".into(), Value::String(text_field(obj, "container", true)?.unwrap()));
        }
        "server" => {
            strict_keys(
                obj,
                &["kind", "url", "name", "workspacePath", "serverId", "tokenCredentialKey"],
            )?;
            match obj.get("url") {
                Some(Value::String(s)) if is_valid_url(s) => {
                    out.insert("url".into(), Value::String(s.clone()));
                }
                _ => return inv("url must be a valid URL"),
            }
            for k in ["name", "workspacePath", "serverId", "tokenCredentialKey"] {
                if let Some(v) = text_field(obj, k, false)? {
                    out.insert(k.into(), Value::String(v));
                }
            }
        }
        _ => return inv("target.kind invalid"),
    }
    Ok(Value::Object(out))
}

fn validate_root(input: &Value) -> ServiceResult<Value> {
    let obj = input.as_object().ok_or_else(|| ServiceError::Invalid("root must be an object".into()))?;
    strict_keys(obj, &["rootPath", "position", "isPrimary"])?;
    let root_path = text_field(obj, "rootPath", true)?.unwrap();
    let position = int_field(obj, "position", 0, i64::MAX)?.ok_or_else(|| ServiceError::Invalid("position required".into()))?;
    let is_primary = match obj.get("isPrimary") {
        Some(Value::Bool(b)) => *b,
        _ => return inv("isPrimary must be a boolean"),
    };
    let mut out = Map::new();
    out.insert("rootPath".into(), Value::String(root_path));
    out.insert("position".into(), Value::Number(position.into()));
    out.insert("isPrimary".into(), Value::Bool(is_primary));
    Ok(Value::Object(out))
}

fn validate_roots(input: &Value) -> ServiceResult<Vec<Value>> {
    let arr = input.as_array().ok_or_else(|| ServiceError::Invalid("roots must be an array".into()))?;
    arr.iter().map(validate_root).collect()
}

/// cacheSchema + refine: unique rootPath, exactly one primary root when any roots.
fn validate_cache(input: &Value) -> ServiceResult<(String, String, Vec<Value>)> {
    let obj = input.as_object().ok_or_else(|| ServiceError::Invalid("project must be an object".into()))?;
    strict_keys(obj, &["projectId", "name", "roots"])?;
    let project_id = text_field(obj, "projectId", true)?.unwrap();
    let name = text_field(obj, "name", true)?.unwrap();
    let roots = validate_roots(obj.get("roots").unwrap_or(&Value::Null))?;
    let unique = roots
        .iter()
        .map(|r| r["rootPath"].as_str().unwrap_or("").to_string())
        .collect::<std::collections::HashSet<_>>();
    let primaries = roots.iter().filter(|r| r["isPrimary"].as_bool() == Some(true)).count();
    if unique.len() != roots.len() || (!roots.is_empty() && primaries != 1) {
        return inv("remote-project.invalid-roots");
    }
    Ok((project_id, name, roots))
}

/// `remote:server:<serverId>:/` parse: the stable Source server id of a resolved host id.
fn source_server_id(resolved_id: &str) -> Option<String> {
    let rest = resolved_id.strip_prefix("remote:server:")?;
    let seg = rest.split(':').next()?;
    if seg.is_empty() {
        None
    } else {
        Some(seg.to_string())
    }
}

// ---------- row mapping (index.ts entry() / readRemoteProjectDirectory) ----------

fn entry_from_row(
    entry_id: String,
    host_id: String,
    remote_project_id: Option<String>,
    cached_name: String,
    cached_roots_json: String,
    legacy_workspace_json: Option<String>,
    last_synced_at: Option<i64>,
    initial_position: Option<i64>,
) -> ServiceResult<Value> {
    let roots_raw: Value = serde_json::from_str(&cached_roots_json)?;
    let roots = validate_roots(&roots_raw)?;
    let legacy = match &legacy_workspace_json {
        Some(s) => serde_json::from_str(s)?,
        None => Value::Null,
    };
    let mut o = Map::new();
    o.insert("id".into(), Value::String(entry_id));
    o.insert("hostId".into(), Value::String(host_id));
    o.insert("projectId".into(), remote_project_id.map(Value::String).unwrap_or(Value::Null));
    o.insert("name".into(), Value::String(cached_name));
    o.insert("roots".into(), Value::Array(roots));
    o.insert("legacyWorkspace".into(), legacy);
    o.insert("lastSyncedAt".into(), last_synced_at.map(|n| Value::Number(n.into())).unwrap_or(Value::Null));
    if let Some(p) = initial_position {
        o.insert("initialPosition".into(), Value::Number(p.into()));
    }
    Ok(Value::Object(o))
}

const ENTRY_COLS: &str =
    "entry_id,host_id,remote_project_id,cached_name,cached_roots_json,legacy_workspace_json,last_synced_at,initial_position";

fn read_entry(conn: &Connection, entry_id: &str) -> ServiceResult<Option<Value>> {
    let sql = format!("SELECT {ENTRY_COLS} FROM remote_project_entries WHERE entry_id=?");
    conn.query_row(&sql, params![entry_id], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Option<String>>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, Option<String>>(5)?,
            r.get::<_, Option<i64>>(6)?,
            r.get::<_, Option<i64>>(7)?,
        ))
    })
    .optional()?
    .map(|(a, b, c, d, e, f, g, h)| entry_from_row(a, b, c, d, e, f, g, h))
    .transpose()
}

/// Directory read against the caller's connection (read transaction owned by the caller).
pub fn read_remote_project_directory(conn: &Connection) -> ServiceResult<Value> {
    let mut hosts = vec![];
    {
        let mut st = conn.prepare(
            "SELECT host_id,membership_id,kind,target_json,position,last_connection_status,last_connection_error,last_opened_at FROM hosts WHERE host_id<>'local' AND target_json IS NOT NULL ORDER BY position,host_id",
        )?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, Option<i64>>(7)?,
            ))
        })?;
        for row in rows {
            let (id, membership, kind, target_json, position, last_status, last_error, last_opened) = row?;
            let membership = membership.filter(|m| !js_trim(m).is_empty());
            let Some(membership) = membership else {
                return inv("hosts.membership_id invalid");
            };
            let target = match &target_json {
                Some(s) => validate_target(&serde_json::from_str::<Value>(s)?)?,
                None => Value::Null,
            };
            let mut h = Map::new();
            h.insert("id".into(), Value::String(id));
            h.insert("membershipId".into(), Value::String(membership));
            h.insert("kind".into(), kind.map(Value::String).unwrap_or(Value::Null));
            h.insert("target".into(), target);
            h.insert("position".into(), Value::Number(position.into()));
            if let Some(s) = last_status {
                h.insert("lastConnectionStatus".into(), Value::String(s));
            }
            if let Some(s) = last_error {
                h.insert("lastConnectionError".into(), Value::String(s));
            }
            if let Some(n) = last_opened {
                h.insert("lastOpenedAt".into(), Value::Number(n.into()));
            }
            hosts.push(Value::Object(h));
        }
    }
    let mut entries = vec![];
    {
        let sql = format!("SELECT {ENTRY_COLS} FROM remote_project_entries ORDER BY rowid");
        let mut st = conn.prepare(&sql)?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, Option<i64>>(6)?,
                r.get::<_, Option<i64>>(7)?,
            ))
        })?;
        for row in rows {
            let (a, b, c, d, e, f, g, h) = row?;
            entries.push(entry_from_row(a, b, c, d, e, f, g, h)?);
        }
    }
    Ok(serde_json::json!({"hosts": hosts, "entries": entries}))
}

fn directory_host(conn: &Connection, host_id: &str) -> ServiceResult<Option<Value>> {
    let dir = read_remote_project_directory(conn)?;
    Ok(dir["hosts"]
        .as_array()
        .and_then(|hs| hs.iter().find(|h| h["id"].as_str() == Some(host_id)).cloned()))
}

fn assert_host_capacity(conn: &Connection) -> ServiceResult<()> {
    let n: i64 = conn.query_row(
        "SELECT count(*) FROM hosts WHERE host_id<>'local' AND target_json IS NOT NULL",
        [],
        |r| r.get(0),
    )?;
    if n >= HOST_LIMIT {
        return perr("remote-project.host-limit");
    }
    Ok(())
}

// ---------- service ----------

pub struct RemoteProjectsService {
    conn: Mutex<Connection>,
    controller: bool,
    now: Box<dyn Fn() -> i64 + Send + Sync>,
}

impl RemoteProjectsService {
    /// Open (and schema-prepare) the shared project-storage database.
    pub fn open(db_path: &Path, controller: bool) -> ServiceResult<Self> {
        let conn = Connection::open(db_path)?;
        conn.execute_batch("PRAGMA foreign_keys=ON")?;
        crate::project::add_project_schema(&conn)?;
        Ok(Self::from_connection(conn, controller))
    }
    pub fn from_connection(conn: Connection, controller: bool) -> Self {
        Self::migrate_entry_columns(&conn).expect("remote-project entry columns");
        Self { conn: Mutex::new(conn), controller, now: Box::new(now_ms) }
    }
    pub fn with_clock(mut self, now: Box<dyn Fn() -> i64 + Send + Sync>) -> Self {
        self.now = now;
        self
    }
    /// Raw storage handle (test fixtures and assembly SQL pokes, like the TS injected connection).
    pub fn connection(&self) -> &Mutex<Connection> {
        &self.conn
    }
    /// migration-order parity: `initial_position` may be absent on hub-created schemas.
    fn migrate_entry_columns(conn: &Connection) -> ServiceResult<()> {
        let mut st = conn.prepare("PRAGMA table_info(remote_project_entries)")?;
        let cols: Vec<String> = st
            .query_map([], |r| r.get::<_, String>(1))?
            .collect::<Result<_, _>>()?;
        if !cols.iter().any(|c| c == "initial_position") {
            conn.execute_batch("ALTER TABLE remote_project_entries ADD COLUMN initial_position INTEGER")?;
        }
        Ok(())
    }

    fn next_version(&self, previous: Option<i64>) -> i64 {
        (self.now)().max(previous.unwrap_or(0) + 1)
    }
    fn require_controller(&self) -> ServiceResult<()> {
        if !self.controller {
            return perr("remote-project.controller-only");
        }
        Ok(())
    }
    fn require_remote(&self, id: &Value) -> ServiceResult<String> {
        self.require_controller()?;
        let Some(s) = id.as_str() else { return inv("id must be a string") };
        let s = js_trim(s);
        if s.is_empty() {
            return inv("id must be non-empty");
        }
        if s == "local" {
            return perr("remote-project.local-host");
        }
        Ok(s.to_string())
    }

    /// RPC dispatch. `after_change` fires after committed mutations (assembly broadcasts
    /// `state:projects`); unchanged refreshes consume the CAS version without firing it.
    pub fn call(&self, method: &str, a: &[Value], after_change: &dyn Fn()) -> ServiceResult<Value> {
        match method {
            "readDirectory" => self.read_directory(),
            "connectHost" => self.connect_host(a.first().unwrap_or(&Value::Null)),
            "saveHost" => self.save_host(a.first().unwrap_or(&Value::Null), after_change),
            "bindHost" => self.bind_host(a.first().unwrap_or(&Value::Null), after_change),
            "removeHost" => self.remove_host(a.first().unwrap_or(&Value::Null), after_change),
            "addEntry" => self.add_entry(a.first().unwrap_or(&Value::Null), after_change),
            "refreshEntry" => self.refresh_entry(a.first().unwrap_or(&Value::Null), after_change),
            "removeEntry" => self.remove_entry(a.first().unwrap_or(&Value::Null), after_change),
            _ => Err(ServiceError::UnknownMethod(format!("remote-projects.{method}"))),
        }
    }

    pub fn read_directory(&self) -> ServiceResult<Value> {
        if !self.controller {
            return Ok(serde_json::json!({"hosts": [], "entries": []}));
        }
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        read_remote_project_directory(&conn)
    }

    fn connect_host(&self, id: &Value) -> ServiceResult<Value> {
        let id = self.require_remote(id)?;
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        if directory_host(&conn, &id)?.is_none() {
            return perr("remote-project.host-not-found");
        }
        // The connector (connection manager retain path) is an assembly port; not wired in the hub.
        perr("remote-project.connector-unavailable")
    }

    fn save_host(&self, input: &Value, after_change: &dyn Fn()) -> ServiceResult<Value> {
        let obj = input.as_object().ok_or_else(|| ServiceError::Invalid("saveHost params must be an object".into()))?;
        let id = self.require_remote(obj.get("id").unwrap_or(&Value::Null))?;
        let target = validate_target(obj.get("target").unwrap_or(&Value::Null))?;
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing: Option<String> = tx
            .query_row(
                "SELECT membership_id FROM hosts WHERE host_id=? AND target_json IS NOT NULL",
                params![id],
                |r| r.get(0),
            )
            .optional()?;
        if existing.is_none() {
            assert_host_capacity(&tx)?;
        }
        let kind = target["kind"].as_str().unwrap_or("").to_string();
        let membership = existing.unwrap_or_else(uuid4);
        tx.execute(
            "INSERT INTO hosts(host_id,kind,target_json,membership_id,position) VALUES(?,?,?,?,(SELECT coalesce(max(position),-1)+1 FROM hosts))
             ON CONFLICT(host_id) DO UPDATE SET kind=excluded.kind,target_json=excluded.target_json,membership_id=excluded.membership_id",
            params![id, kind, serde_json::to_string(&target)?, membership],
        )?;
        let host = directory_host(&tx, &id)?;
        tx.commit()?;
        after_change();
        host.ok_or_else(|| ServiceError::Project("remote-project.host-not-found".into()))
    }

    fn bind_host(&self, input: &Value, after_change: &dyn Fn()) -> ServiceResult<Value> {
        let obj = input.as_object().ok_or_else(|| ServiceError::Invalid("bindHost params must be an object".into()))?;
        let id = self.require_remote(obj.get("id").unwrap_or(&Value::Null))?;
        let membership_id = text_field(obj, "membershipId", true)?.unwrap();
        let resolved_id = match obj.get("resolvedId") {
            Some(Value::String(s)) if s.starts_with("remote:server:") => s.clone(),
            _ => return perr("remote-project.invalid-source"),
        };
        let create_distinct = obj.get("createDistinctHost").and_then(Value::as_bool).unwrap_or(false);
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let source: Option<(String, Option<String>, String)> = tx
            .query_row(
                "SELECT kind,target_json,membership_id FROM hosts WHERE host_id=? AND membership_id=? AND target_json IS NOT NULL",
                params![id, membership_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?)),
            )
            .optional()?;
        let Some((source_kind, source_target_json, source_membership)) = source else {
            tx.commit()?;
            return Ok(Value::Null);
        };
        let source_target_json = source_target_json.unwrap_or_else(|| "null".into());
        let source_target = validate_target(&serde_json::from_str::<Value>(&source_target_json)?)?;
        // URL aliases use the server prefix before the first handshake; only a fixed serverId
        // makes a stable Source.
        let url_alias = source_target["kind"].as_str() == Some("server")
            && source_target.get("serverId").map(Value::is_null).unwrap_or(true);
        let distinct_source =
            id.starts_with("remote:server:") && id != resolved_id && !url_alias;
        if distinct_source && !create_distinct {
            return perr("remote-project.source-identity-changed");
        }
        let target_json = if source_target["kind"].as_str() == Some("server") {
            let mut t = source_target.clone();
            if let Some(sid) = source_server_id(&resolved_id) {
                t["serverId"] = Value::String(sid);
            }
            serde_json::to_string(&t)?
        } else {
            source_target_json.clone()
        };
        let result: Option<Value>;
        if distinct_source {
            if let Some(retained) = directory_host(&tx, &resolved_id)? {
                result = Some(retained);
            } else {
                assert_host_capacity(&tx)?;
                // A reinstalled Source is a new device identity: confirmation adds a distinct
                // connection only; entries stay with the old Source.
                tx.execute(
                    "INSERT INTO hosts(host_id,kind,target_json,membership_id,position)
                     VALUES(?,?,?,?,(SELECT coalesce(max(position),-1)+1 FROM hosts))
                     ON CONFLICT(host_id) DO UPDATE SET kind=excluded.kind,target_json=excluded.target_json,membership_id=excluded.membership_id",
                    params![resolved_id, source_kind, target_json, uuid4()],
                )?;
                result = directory_host(&tx, &resolved_id)?;
            }
        } else {
            if id != resolved_id {
                let authoritative: Option<i64> = tx
                    .query_row(
                        "SELECT 1 FROM projects WHERE host_id IN (?,?) LIMIT 1",
                        params![id, resolved_id],
                        |r| r.get(0),
                    )
                    .optional()?;
                if authoritative.is_some() {
                    return perr("remote-project.authoritative-host");
                }
                let retained: Option<i64> = tx
                    .query_row(
                        "SELECT 1 FROM hosts WHERE host_id=? AND target_json IS NOT NULL",
                        params![resolved_id],
                        |r| r.get(0),
                    )
                    .optional()?;
                if retained.is_none() {
                    tx.execute(
                        "INSERT INTO hosts(host_id,kind,target_json,membership_id,position,last_connection_status,last_connection_error,last_opened_at)
                         SELECT ?,kind,target_json,membership_id,position,last_connection_status,last_connection_error,last_opened_at FROM hosts WHERE host_id=?
                         ON CONFLICT(host_id) DO UPDATE SET kind=excluded.kind,target_json=excluded.target_json,membership_id=excluded.membership_id",
                        params![resolved_id, id],
                    )?;
                }
                // Duplicate entries of one physical Source keep the target entry ID; late
                // responses die with the old ID.
                tx.execute(
                    "DELETE FROM remote_project_entries WHERE host_id=? AND remote_project_id IS NOT NULL
                     AND remote_project_id IN (SELECT remote_project_id FROM remote_project_entries WHERE host_id=?)",
                    params![id, resolved_id],
                )?;
                tx.execute(
                    "UPDATE remote_project_entries SET host_id=? WHERE host_id=?",
                    params![resolved_id, id],
                )?;
                tx.execute("DELETE FROM hosts WHERE host_id=?", params![id])?;
            }
            if source_target["kind"].as_str() == Some("server") {
                tx.execute(
                    "UPDATE hosts SET target_json=? WHERE host_id=? AND membership_id=?",
                    params![target_json, resolved_id, source_membership],
                )?;
            }
            result = directory_host(&tx, &resolved_id)?;
        }
        let changed = result.is_some() && id != resolved_id;
        tx.commit()?;
        if changed {
            after_change();
        }
        Ok(result.unwrap_or(Value::Null))
    }

    fn remove_host(&self, id: &Value, after_change: &dyn Fn()) -> ServiceResult<Value> {
        let id = self.require_remote(id)?;
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // A local remove must not cascade authoritative projects; a migrated local table holds none.
        let authoritative: Option<i64> = tx
            .query_row("SELECT 1 FROM projects WHERE host_id=? LIMIT 1", params![id], |r| r.get(0))
            .optional()?;
        if authoritative.is_some() {
            return perr("remote-project.authoritative-host");
        }
        tx.execute("DELETE FROM remote_project_entries WHERE host_id=?", params![id])?;
        let affected = tx.execute("DELETE FROM hosts WHERE host_id=?", params![id])?;
        tx.commit()?;
        if affected > 0 {
            after_change();
        }
        Ok(Value::Null)
    }

    fn add_entry(&self, input: &Value, after_change: &dyn Fn()) -> ServiceResult<Value> {
        let obj = input.as_object().ok_or_else(|| ServiceError::Invalid("addEntry params must be an object".into()))?;
        let host_id = self.require_remote(obj.get("hostId").unwrap_or(&Value::Null))?;
        let expected_membership = text_field(obj, "expectedMembershipId", false)?;
        let (project_id, name, roots) = validate_cache(obj.get("project").unwrap_or(&Value::Null))?;
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let host_exists: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM hosts WHERE host_id=? AND target_json IS NOT NULL",
                params![host_id],
                |r| r.get(0),
            )
            .optional()?;
        if host_exists.is_none() {
            return perr("remote-project.host-not-found");
        }
        // Deleting and re-adding the same device during connect must not let an old wizard
        // register entries on the new membership.
        if let Some(expected) = expected_membership {
            let actual: Option<String> = tx
                .query_row("SELECT membership_id FROM hosts WHERE host_id=?", params![host_id], |r| r.get(0))
                .optional()?
                .flatten();
            if actual.as_deref() != Some(expected.as_str()) {
                return perr("remote-project.host-removed");
            }
        }
        let old: Option<(String, Option<i64>)> = tx
            .query_row(
                "SELECT entry_id,last_synced_at FROM remote_project_entries WHERE host_id=? AND remote_project_id=?",
                params![host_id, project_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let entry_id = old.as_ref().map(|(id, _)| id.clone()).unwrap_or_else(uuid4);
        let version = self.next_version(old.as_ref().and_then(|(_, v)| *v));
        tx.execute(
            "INSERT INTO remote_project_entries(entry_id,host_id,remote_project_id,cached_name,cached_roots_json,last_synced_at) VALUES(?,?,?,?,?,?)
             ON CONFLICT(entry_id) DO UPDATE SET cached_name=excluded.cached_name,cached_roots_json=excluded.cached_roots_json,last_synced_at=excluded.last_synced_at",
            params![entry_id, host_id, project_id, name, serde_json::to_string(&roots)?, version],
        )?;
        let entry = read_entry(&tx, &entry_id)?;
        tx.commit()?;
        after_change();
        entry.ok_or_else(|| ServiceError::Project("remote-project.entry-missing".into()))
    }

    fn refresh_entry(&self, input: &Value, after_change: &dyn Fn()) -> ServiceResult<Value> {
        self.require_controller()?;
        let obj = input.as_object().ok_or_else(|| ServiceError::Invalid("refreshEntry params must be an object".into()))?;
        let entry_id = text_field(obj, "entryId", true)?.unwrap();
        let expected: Option<i64> = match obj.get("expectedLastSyncedAt") {
            None => return inv("expectedLastSyncedAt required"),
            Some(Value::Null) => None,
            Some(Value::Number(n)) => n
                .as_i64()
                .or_else(|| n.as_f64().filter(|f| f.fract() == 0.0 && *f >= 0.0).map(|f| f as i64))
                .filter(|n| *n >= 0)
                .into(),
            _ => return inv("expectedLastSyncedAt must be a non-negative integer or null"),
        };
        let (project_id, name, roots) = validate_cache(obj.get("project").unwrap_or(&Value::Null))?;
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // Delete-then-re-add changes the entry ID; the version compare blocks late responses
        // from overwriting the new cache.
        let previous: Option<(String, Option<String>, String, String)> = tx
            .query_row(
                "SELECT host_id,remote_project_id,cached_name,cached_roots_json FROM remote_project_entries
                 WHERE entry_id=? AND last_synced_at IS ? AND (remote_project_id IS NULL OR remote_project_id=? OR remote_project_id LIKE ?)",
                params![entry_id, expected, project_id, format!("{LEGACY_SINGLE_ROOT_PROJECT_PREFIX}%")],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let Some((prev_host, prev_project, prev_name, prev_roots)) = previous else {
            tx.commit()?;
            return Ok(Value::Bool(false));
        };
        let prev_is_legacy = prev_project
            .as_deref()
            .map(|p| p.starts_with(LEGACY_SINGLE_ROOT_PROJECT_PREFIX))
            .unwrap_or(true);
        if prev_is_legacy {
            let duplicate: Option<i64> = tx
                .query_row(
                    "SELECT 1 FROM remote_project_entries WHERE host_id=? AND remote_project_id=? AND entry_id<>?",
                    params![prev_host, project_id, entry_id],
                    |r| r.get(0),
                )
                .optional()?;
            if duplicate.is_some() {
                // Several legacy cwds can resolve to one project; keep the resolved entry ID and
                // drop this legacy entry through the CAS.
                tx.execute("DELETE FROM remote_project_entries WHERE entry_id=?", params![entry_id])?;
                tx.commit()?;
                after_change();
                return Ok(Value::Bool(true));
            }
        }
        let roots_json = serde_json::to_string(&roots)?;
        let version = self.next_version(expected);
        tx.execute(
            "UPDATE remote_project_entries SET remote_project_id=?,cached_name=?,cached_roots_json=?,last_synced_at=? WHERE entry_id=?",
            params![project_id, name, roots_json, version, entry_id],
        )?;
        let changed =
            prev_project.as_deref() != Some(project_id.as_str()) || prev_name != name || prev_roots != roots_json;
        tx.commit()?;
        // An unchanged refresh still consumes the version but does not broadcast, avoiding a
        // refresh read-back feedback loop.
        if changed {
            after_change();
        }
        Ok(Value::Bool(true))
    }

    fn remove_entry(&self, id: &Value, after_change: &dyn Fn()) -> ServiceResult<Value> {
        self.require_controller()?;
        let Some(s) = id.as_str() else { return inv("id must be a string") };
        let s = js_trim(s);
        if s.is_empty() {
            return inv("id must be non-empty");
        }
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let affected = conn.execute("DELETE FROM remote_project_entries WHERE entry_id=?", params![s])?;
        if affected > 0 {
            after_change();
        }
        Ok(Value::Null)
    }
}

// ---------- remote-projects/connection-membership.ts ----------

fn js_truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().map(|f| f != 0.0 && !f.is_nan()).unwrap_or(false),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

/// `stripRemoteTargetSecrets`: ssh drops password/privateKeyPassphrase; server drops token.
pub fn strip_remote_target_secrets(target: &Value) -> Value {
    let Some(obj) = target.as_object() else { return target.clone() };
    let mut out = obj.clone();
    match obj.get("kind").and_then(Value::as_str) {
        Some("ssh") => {
            out.remove("password");
            out.remove("privateKeyPassphrase");
        }
        Some("server") => {
            out.remove("token");
        }
        _ => {}
    }
    Value::Object(out)
}

/// Value → `RemoteTarget` (only the fields the identity builders read).
fn remote_target_from_value(target: &Value) -> Option<crate::bots_workspace::RemoteTarget> {
    let obj = target.as_object()?;
    let s = |k: &str| obj.get(k).and_then(Value::as_str).map(str::to_string);
    match obj.get("kind").and_then(Value::as_str)? {
        "ssh" => Some(crate::bots_workspace::RemoteTarget::Ssh {
            host: s("host")?,
            port: obj.get("port").and_then(Value::as_u64).and_then(|p| u16::try_from(p).ok()),
            username: s("username")?,
        }),
        "wsl" => Some(crate::bots_workspace::RemoteTarget::Wsl { distro: s("distro"), user: s("user") }),
        "docker" => Some(crate::bots_workspace::RemoteTarget::Docker { container: s("container")? }),
        "server" => Some(crate::bots_workspace::RemoteTarget::Server { server_id: s("serverId"), name: s("name"), url: s("url")? }),
        _ => None,
    }
}

/// `remoteProjectHostIdForTarget`.
pub fn remote_project_host_id_for_target(target: &Value, source_server_id: Option<&str>) -> ServiceResult<String> {
    let identity = match source_server_id {
        Some(sid) => crate::bots_workspace::build_server_remote_workspace_identity(sid, "/")
            .map_err(ServiceError::Project)?,
        None => {
            let t = remote_target_from_value(target)
                .ok_or_else(|| ServiceError::Project("remote-project.invalid-host-identity".into()))?;
            crate::bots_workspace::build_remote_workspace_identity("/", &t).map_err(ServiceError::Project)?
        }
    };
    crate::bots_workspace::remote_host_id_from_workspace_identity(&identity)
        .filter(|h| !h.is_empty())
        .ok_or_else(|| ServiceError::Project("remote-project.invalid-host-identity".into()))
}

/// `remoteProjectHostIdForProfile`.
pub fn remote_project_host_id_for_profile(profile: &Value) -> ServiceResult<String> {
    remote_project_host_id_for_target(
        profile.get("target").unwrap_or(&Value::Null),
        profile.get("sourceServerId").and_then(Value::as_str),
    )
}

/// Storage surface of `IRemoteProjectService` used by the membership flows. The hub
/// implements it over its SQLite directory; this crate owns only the orchestration.
pub trait RemoteProjectMembershipStore: Send + Sync {
    fn read_directory(&self) -> ServiceResult<Value>;
    /// `saveHost({id, target})`; returns the stored host (with membershipId).
    fn save_host(&self, id: &str, target: &Value) -> ServiceResult<Value>;
    /// `bindHost({id, membershipId, resolvedId, createDistinctHost?})`.
    fn bind_host(&self, id: &str, membership_id: &Value, resolved_id: &str, create_distinct_host: Option<bool>) -> ServiceResult<bool>;
}

/// Credential load/save used by `prepareRemoteServerConnection` (URL transport keeps using the
/// credential service; the membership service only sees secret-free snapshots).
pub trait RemoteCredentialStore: Send + Sync {
    fn load(&self, key: &str) -> ServiceResult<Option<String>>;
    fn save(&self, key: &str, value: &str) -> ServiceResult<()>;
}

fn host_id_str(host: &Value) -> Option<&str> {
    host.get("id").and_then(Value::as_str)
}

/// Result of `prepareRemoteServerConnection`: call `commit` with the answering server's id.
pub struct PreparedRemoteServerConnection<'a> {
    store: &'a dyn RemoteProjectMembershipStore,
    host_id: String,
    membership_id: Value,
    connection_target: Value,
    /// The connection target including the resolved token (what TS returns as `target`).
    pub target: Value,
}
impl PreparedRemoteServerConnection<'_> {
    pub fn commit(&self, source_server_id: &str) -> ServiceResult<()> {
        let resolved = remote_project_host_id_for_target(&self.connection_target, Some(source_server_id))?;
        let bound = self.store.bind_host(&self.host_id, &self.membership_id, &resolved, None)?;
        if !bound {
            return perr("remote-project.host-removed");
        }
        Ok(())
    }
}

/// `prepareRemoteServerConnection` ("add" | "retain").
pub fn prepare_remote_server_connection<'a>(
    store: &'a dyn RemoteProjectMembershipStore,
    credentials: &dyn RemoteCredentialStore,
    target: &Value,
    intent: &str,
) -> ServiceResult<PreparedRemoteServerConnection<'a>> {
    let directory = store.read_directory()?;
    let empty: Vec<Value> = Vec::new();
    let hosts = directory.get("hosts").and_then(Value::as_array).unwrap_or(&empty);
    let requested_id = remote_project_host_id_for_target(target, None)?;
    let target_server_id = target.get("serverId").and_then(Value::as_str);
    let target_url = target.get("url").and_then(Value::as_str);
    let existing = hosts
        .iter()
        .find(|h| host_id_str(h) == Some(requested_id.as_str()))
        .or_else(|| {
            // `!input.target.serverId`: undefined or empty both allow the URL alias lookup.
            if target_server_id.map(str::is_empty).unwrap_or(true) {
                hosts.iter().find(|h| {
                    h.get("target").and_then(|t| t.get("kind")).and_then(Value::as_str) == Some("server")
                        && h.get("target").and_then(|t| t.get("url")).and_then(Value::as_str) == target_url
                })
            } else {
                None
            }
        });
    if intent == "retain" && existing.is_none() {
        return perr("remote-project.host-removed");
    }
    let saved = existing
        .and_then(|h| h.get("target"))
        .filter(|t| t.get("kind").and_then(Value::as_str) == Some("server"));
    let id = existing
        .and_then(host_id_str)
        .map(str::to_string)
        .unwrap_or(requested_id);
    let target_token = target.get("token").and_then(Value::as_str).filter(|t| !t.is_empty());
    let token_credential_key = match saved.and_then(|s| s.get("tokenCredentialKey")) {
        Some(Value::String(k)) => Some(k.clone()),
        Some(Value::Null) | None => target_token.map(|_| format!("remote-server:{id}:token")),
        Some(other) => Some(other.as_str().unwrap_or_default().to_string()),
    };
    if intent == "add" {
        if let (Some(token), Some(key)) = (target_token, token_credential_key.as_deref().filter(|k| !k.is_empty())) {
            credentials.save(key, token)?;
        }
    }
    let target_out = if intent == "retain" && saved.is_some() {
        saved.cloned().unwrap_or(Value::Null)
    } else {
        let mut out = strip_remote_target_secrets(target);
        if let Some(obj) = out.as_object_mut() {
            if let Some(sid) = saved.and_then(|s| s.get("serverId")).and_then(Value::as_str).filter(|s| !s.is_empty()) {
                obj.insert("serverId".into(), Value::String(sid.to_string()));
            }
            if let Some(k) = token_credential_key.as_deref().filter(|k| !k.is_empty()) {
                obj.insert("tokenCredentialKey".into(), Value::String(k.to_string()));
            }
        }
        out
    };
    let host = if intent == "add" {
        store.save_host(&id, &target_out)?
    } else {
        existing.cloned().unwrap_or(Value::Null)
    };
    let host_target = host.get("target").cloned().unwrap_or(Value::Null);
    if host_target.get("kind").and_then(Value::as_str) != Some("server") {
        return perr("remote-project.invalid-server");
    }
    let key = host_target
        .get("tokenCredentialKey")
        .and_then(Value::as_str)
        .filter(|k| !k.is_empty())
        .map(str::to_string);
    let mut connection_target = host_target.clone();
    if let Some(obj) = connection_target.as_object_mut() {
        obj.remove("tokenCredentialKey");
    }
    let token = match &key {
        Some(k) => credentials.load(k)?.filter(|t| !t.is_empty()),
        None => None,
    };
    if key.is_some() && token.is_none() {
        return perr("remote-project.credential-unavailable");
    }
    let mut returned_target = connection_target.clone();
    if let (Some(obj), Some(t)) = (returned_target.as_object_mut(), token) {
        obj.insert("token".into(), Value::String(t));
    }
    Ok(PreparedRemoteServerConnection {
        store,
        host_id: host_id_str(&host).unwrap_or_default().to_string(),
        membership_id: host.get("membershipId").cloned().unwrap_or(Value::Null),
        connection_target,
        target: returned_target,
    })
}

/// Result of `createRemoteProjectConnectionAdmission`: the deferred membership binding.
pub struct RemoteProjectConnectionAdmission<'a> {
    store: &'a dyn RemoteProjectMembershipStore,
    host_id: String,
    membership_id: Value,
    profile_target: Value,
    confirm_identity_change: bool,
}
impl RemoteProjectConnectionAdmission<'_> {
    pub fn commit(&self, source_server_id: &str) -> ServiceResult<()> {
        let resolved = remote_project_host_id_for_target(&self.profile_target, Some(source_server_id))?;
        let bound = self.store.bind_host(&self.host_id, &self.membership_id, &resolved, Some(self.confirm_identity_change))?;
        if !bound {
            return perr("remote-project.host-removed");
        }
        Ok(())
    }
}

/// `createRemoteProjectConnectionAdmission(...)(input)`: validates/saves the host now and
/// returns the deferred bind.
pub fn create_remote_project_connection_admission<'a>(
    store: &'a dyn RemoteProjectMembershipStore,
    profile: &Value,
    intent: &str,
    confirm_identity_change: bool,
) -> ServiceResult<RemoteProjectConnectionAdmission<'a>> {
    let id = remote_project_host_id_for_profile(profile)?;
    let host = if intent == "add" {
        Some(store.save_host(&id, profile.get("target").unwrap_or(&Value::Null))?)
    } else {
        let directory = store.read_directory()?;
        let empty: Vec<Value> = Vec::new();
        let hosts = directory.get("hosts").and_then(Value::as_array).unwrap_or(&empty);
        hosts.iter().find(|h| host_id_str(h) == Some(id.as_str())).cloned()
    };
    let Some(host) = host else {
        return perr("remote-project.host-removed");
    };
    Ok(RemoteProjectConnectionAdmission {
        store,
        host_id: host_id_str(&host).unwrap_or_default().to_string(),
        membership_id: host.get("membershipId").cloned().unwrap_or(Value::Null),
        profile_target: profile.get("target").cloned().unwrap_or(Value::Null),
        confirm_identity_change,
    })
}

// ---------- remote-projects/workspace-settings.ts ----------

/// Session-entry key: local entries key on workspacePath; remote on the (trimmed)
/// workspaceIdentity, rebuilt from path+target when absent.
fn session_entry_key(entry: &Value) -> ServiceResult<String> {
    if entry.get("kind").and_then(Value::as_str) == Some("local") {
        return Ok(entry.get("workspacePath").and_then(Value::as_str).unwrap_or_default().to_string());
    }
    let identity = entry
        .get("workspaceIdentity")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    match identity {
        Some(i) => Ok(i),
        None => {
            let target = remote_target_from_value(entry.get("target").unwrap_or(&Value::Null))
                .ok_or_else(|| ServiceError::Project("remote-project.invalid-host-identity".into()))?;
            let path = entry.get("workspacePath").and_then(Value::as_str).unwrap_or_default();
            crate::bots_workspace::build_remote_workspace_identity(path, &target).map_err(ServiceError::Project)
        }
    }
}

/// `projectWorkspaceSettings`: one-way compatibility projection over a single SQLite snapshot.
pub fn project_workspace_settings(projects: &Value, directory: &Value, settings: &Value) -> ServiceResult<Value> {
    let mut local_paths: Vec<String> = Vec::new();
    if let Some(arr) = projects.as_array() {
        for project in arr {
            if js_truthy(project.get("deleted")) {
                continue;
            }
            if let Some(roots) = project.get("roots").and_then(Value::as_array) {
                for root in roots {
                    if let Some(p) = root.get("rootPath").and_then(Value::as_str) {
                        if !local_paths.iter().any(|x| x == p) {
                            local_paths.push(p.to_string());
                        }
                    }
                }
            }
        }
    }
    let mut session: Vec<Value> = local_paths
        .iter()
        .map(|p| json!({"kind": "local", "workspacePath": p, "workspacePurpose": "project"}))
        .collect();
    let empty: Vec<Value> = Vec::new();
    let host_list = directory.get("hosts").and_then(Value::as_array).unwrap_or(&empty);
    let host_by_id = |id: &str| host_list.iter().find(|h| host_id_str(h) == Some(id));
    let mut identity_order: Vec<String> = local_paths.clone();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    if let Some(entries) = directory.get("entries").and_then(Value::as_array) {
        for entry in entries {
            let Some(host) = entry.get("hostId").and_then(Value::as_str).and_then(host_by_id) else { continue };
            if !js_truthy(host.get("target")) {
                continue;
            }
            let roots = entry.get("roots").and_then(Value::as_array).filter(|r| !r.is_empty());
            let paths: Vec<String> = match roots {
                Some(roots) => roots.iter().filter_map(|r| r.get("rootPath").and_then(Value::as_str).map(str::to_string)).collect(),
                None => entry
                    .get("legacyWorkspace")
                    .and_then(|l| l.get("workspacePath"))
                    .and_then(Value::as_str)
                    .map(|p| vec![p.to_string()])
                    .unwrap_or_default(),
            };
            for workspace_path in paths {
                let hid = host_id_str(host).unwrap_or_default();
                let stable_key = crate::bots_workspace::build_remote_host_workspace_identity(hid, &workspace_path)
                    .map_err(ServiceError::Project)?;
                if !seen.insert(stable_key.clone()) {
                    continue;
                }
                identity_order.push(stable_key);
                let legacy = entry
                    .get("legacyWorkspace")
                    .filter(|l| l.get("workspacePath").and_then(Value::as_str) == Some(workspace_path.as_str()));
                let target = legacy
                    .and_then(|l| l.get("target"))
                    .filter(|t| !t.is_null())
                    .cloned()
                    .unwrap_or_else(|| host.get("target").cloned().unwrap_or(Value::Null));
                let legacy_identity = legacy
                    .and_then(|l| l.get("workspaceIdentity"))
                    .and_then(Value::as_str)
                    .filter(|i| {
                        crate::bots_workspace::parse_remote_workspace_identity(i)
                            .map(|p| p.kind != "server")
                            .unwrap_or(false)
                    })
                    .map(str::to_string);
                let workspace_identity = match legacy_identity {
                    Some(i) => i,
                    None => {
                        let t = remote_target_from_value(&target)
                            .ok_or_else(|| ServiceError::Project("remote-project.invalid-host-identity".into()))?;
                        crate::bots_workspace::build_remote_workspace_identity(&workspace_path, &t).map_err(ServiceError::Project)?
                    }
                };
                let mut obj = legacy.and_then(|l| l.as_object().cloned()).unwrap_or_default();
                obj.insert("kind".into(), Value::String("remote".into()));
                obj.insert("workspacePath".into(), Value::String(workspace_path.clone()));
                obj.insert("workspaceIdentity".into(), Value::String(workspace_identity));
                obj.insert("workspacePurpose".into(), Value::String("project".into()));
                obj.insert("target".into(), target);
                let last_opened = legacy
                    .and_then(|l| l.get("lastOpenedAt"))
                    .filter(|v| !v.is_null())
                    .cloned()
                    .or_else(|| host.get("lastOpenedAt").filter(|v| !v.is_null()).cloned())
                    .unwrap_or_else(|| json!(0));
                obj.insert("lastOpenedAt".into(), last_opened);
                let status = legacy
                    .and_then(|l| l.get("lastConnectionStatus"))
                    .filter(|v| !v.is_null())
                    .cloned()
                    .unwrap_or_else(|| json!("connected"));
                obj.insert("lastConnectionStatus".into(), status);
                session.push(Value::Object(obj));
            }
        }
    }
    // `settings.lastActiveWorkspace === undefined` only: a present null is an explicit clear.
    let mut active = match settings.get("lastActiveWorkspace") {
        None => {
            // JS `arr[lastActiveTabIndex ?? 0]`: missing/null -> 0; negative/fractional -> undefined.
            let idx = match settings.get("lastActiveTabIndex") {
                None | Some(Value::Null) => Some(0usize),
                Some(v) => v.as_u64().map(|i| i as usize),
            };
            idx.and_then(|i| {
                    settings
                        .get("lastWorkspaceSession")
                        .and_then(Value::as_array)
                        .and_then(|a| a.get(i))
                        .cloned()
                })
                .unwrap_or(Value::Null)
        }
        Some(v) => v.clone(),
    };
    if active.get("kind").and_then(Value::as_str) == Some("remote") {
        let identity = session_entry_key(&active)?;
        let mut host = crate::bots_workspace::remote_host_id_from_workspace_identity(&identity)
            .and_then(|id| host_by_id(&id));
        if host.is_none()
            && crate::bots_workspace::parse_remote_workspace_identity(&identity).map(|p| p.kind != "server").unwrap_or(true)
        {
            let active_path = active.get("workspacePath").and_then(Value::as_str).unwrap_or_default();
            let route = remote_target_from_value(active.get("target").unwrap_or(&Value::Null))
                .and_then(|t| crate::bots_workspace::build_remote_workspace_identity(active_path, &t).ok())
                .and_then(|i| crate::bots_workspace::remote_host_id_from_workspace_identity(&i));
            let matches: Vec<&Value> = match &route {
                Some(route) => host_list
                    .iter()
                    .filter(|candidate| {
                        js_truthy(candidate.get("target"))
                            && remote_target_from_value(candidate.get("target").unwrap())
                                .and_then(|t| crate::bots_workspace::build_remote_workspace_identity(active_path, &t).ok())
                                .and_then(|i| crate::bots_workspace::remote_host_id_from_workspace_identity(&i))
                                .as_deref()
                                == Some(route.as_str())
                    })
                    .collect(),
                None => Vec::new(),
            };
            if matches.len() == 1 {
                host = Some(matches[0]);
            }
        }
        let retained = host.is_some_and(|h| {
            let hid = host_id_str(h).unwrap_or_default();
            directory
                .get("entries")
                .and_then(Value::as_array)
                .unwrap_or(&empty)
                .iter()
                .any(|entry| {
                    entry.get("hostId").and_then(Value::as_str) == Some(hid)
                        && (entry
                            .get("roots")
                            .and_then(Value::as_array)
                            .map(|roots| {
                                roots.iter().any(|r| {
                                    r.get("rootPath").and_then(Value::as_str)
                                        == active.get("workspacePath").and_then(Value::as_str)
                                })
                            })
                            .unwrap_or(false)
                            || entry
                                .get("legacyWorkspace")
                                .and_then(|l| l.get("workspacePath"))
                                .and_then(Value::as_str)
                                == active.get("workspacePath").and_then(Value::as_str))
                })
        });
        let host_target = host.and_then(|h| h.get("target")).filter(|t| !t.is_null());
        active = match host.zip(host_target) {
            Some((h, t)) if retained || active.get("workspacePurpose").and_then(Value::as_str) == Some("conversation") => {
                let mut obj = active.as_object().cloned().unwrap_or_default();
                obj.insert("target".into(), t.clone());
                let identity = crate::bots_workspace::build_remote_host_workspace_identity(
                    host_id_str(h).unwrap_or_default(),
                    active.get("workspacePath").and_then(Value::as_str).unwrap_or_default(),
                )
                .map_err(ServiceError::Project)?;
                obj.insert("workspaceIdentity".into(), Value::String(identity));
                Value::Object(obj)
            }
            _ => Value::Null,
        };
    }
    let active_index: i64 = if active.is_null() || !active.is_object() {
        -1
    } else {
        let key = session_entry_key(&active)?;
        identity_order.iter().position(|k| k == &key).map(|i| i as i64).unwrap_or(-1)
    };
    let recent: Vec<Value> = local_paths.iter().take(10).map(|p| json!(p)).collect();
    Ok(json!({
        "lastActiveWorkspace": active,
        "lastWorkspaceSession": session,
        "recentProjects": recent,
        "lastActiveTabIndex": active_index.max(0),
    }))
}
