//! `db-profile` channel: remote database profile for 2P mode (reference: packages/server/src/
//! dbProfileStore.ts + http.ts GET/PUT /api/v1/db-profile, POST /api/v1/db-profile/test).
//!
//! Contract:
//! - Public connection fields live in `<base>/.zcode/v2/db-profile.json`; the password NEVER
//!   appears there or in any view. It is stored separately in `db-secret` (0600, hub-only).
//! - save: a blank/absent password keeps the stored secret; the query pool invalidates on every
//!   save/clear (the fingerprint carries `updatedAt`, so the next query opens a new connection).
//! - pool: up to POOL_CAP (3) warm connections keyed by that fingerprint. The idle window comes from
//!   `<files>/agent/settings.json` (`dbPoolIdleMinutes`, default 90, 0 = never close by age) and is read
//!   at every check, not at startup. Age eviction runs before the capacity eviction, so the cap only
//!   ever closes a connection that is still inside its window.
//! - test: sent values win over saved ones; an entered password wins over the stored secret.
//! - lastTest persists in `db-status.json` so the settings section shows the last outcome.
//! - availability.visible is true only on Android (reference shows the section inside the APK).
//!
//! The MSSQL connection runs on a dedicated worker thread with its own current-thread tokio
//! runtime (tiberius + rustls). RPC handlers stay synchronous: they post to the worker and wait
//! with a watchdog timeout, the same pattern as the ChatGPT quota probe.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::credential::CredentialService;
use crate::error::{ServiceError, ServiceResult};
use crate::fsutil::atomic_write;

/// Reference limit (`z.string().max(20_000)`): zod counts UTF-16 code units, so do we.
const MAX_SYSTEM_PROMPT: usize = 20_000;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const LOGIN_AND_QUERY_TIMEOUT: Duration = Duration::from_secs(15);
/// Outer watchdog on the RPC thread: inner timeouts (15+15) must fire first.
const WATCHDOG: Duration = Duration::from_secs(40);

/// Public connection facts + the user's custom instructions for the 2P system-prompt section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbPromptContext {
    pub engine: String,
    pub host: String,
    pub port: u16,
    pub database: String,
    pub custom_system_prompt: String,
}

fn profile_file(root: &Path) -> PathBuf {
    root.join("db-profile.json")
}
fn secret_file(root: &Path) -> PathBuf {
    root.join("db-secret")
}
fn status_file(root: &Path) -> PathBuf {
    root.join("db-status.json")
}
fn system_prompt_file(root: &Path) -> PathBuf {
    root.join("db-system-prompt.txt")
}

/// RFC 3339 UTC from SystemTime, no chrono (Howard Hinnant's civil-from-days).
pub fn iso_now() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, mo) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = if mo <= 2 { y + 1 } else { y };
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}

/// Connection parameters resolved for a test or query (saved profile + overrides; entered
/// password wins over the stored secret).
#[derive(Clone)]
pub struct ConnCfg {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub database: String,
    pub encrypt: bool,
}

enum DbReq {
    Test { cfg: ConnCfg, resp: SyncSender<TestOutcome> },
    /// Open (or reuse) the pooled connection now, with nothing to run on it: the startup warm-up.
    Warm { fingerprint: String, cfg: ConnCfg, resp: SyncSender<Result<(), (String, String)>> },
    /// Close every warm connection. The reference's `invalidateDbPool`, posted by save and clear.
    DropAll,
    Query { fingerprint: String, cfg: ConnCfg, sql: String, resp: SyncSender<Result<Value, (String, String)>> },
    Schema { fingerprint: String, cfg: ConnCfg, resp: SyncSender<Result<Value, (String, String)>> },
    PQuery { fingerprint: String, cfg: ConnCfg, sql: String, params: Vec<crate::db_search::PParam>, resp: SyncSender<Result<Value, (String, String)>> },
    /// Meta reads (Meta.DataDictionary, Meta.BusinessRules) with the wider caps.
    QueryMeta { fingerprint: String, cfg: ConnCfg, sql: String, resp: SyncSender<Result<Value, (String, String)>> },
}

struct TestOutcome {
    ok: bool,
    latency_ms: Option<u64>,
    server_version: Option<String>,
    error: Option<String>,
}

/// Certificate-trust words as they arrive from tiberius and rustls. Same
/// list, same order, as `_certTokens` in
/// packages/reev_settings/lib/src/sections/db_profile_text.dart:6-16, so the
/// settings screen and a tool card can never disagree about what failed.
const CERT_TOKENS: [&str; 9] = [
    "certificate",
    "ca cert",
    "unknown issuer",
    "invalid peer",
    "handshake",
    "self-signed",
    "self signed",
    "webpki",
    "tls alert",
];

/// The sentence a certificate-trust failure is reported as, in place of the
/// TLS library's own text. Word for word the English `settingsDbTestCertFailed`
/// string in packages/reev_l10n/lib/l10n/app_en.arb.
const CERT_FAILURE_TEXT: &str = "The server certificate did not validate against the public CAs built into the app. Public CAs work; a self-signed or internal CA is not supported yet.";

/// True when a failure is about certificate trust rather than credentials,
/// reachability or SQL.
fn is_certificate_failure(raw: &str) -> bool {
    let s = raw.to_ascii_lowercase();
    CERT_TOKENS.iter().any(|t| s.contains(t))
}

/// One failure as it leaves this module. A certificate-trust failure becomes
/// the fixed sentence with the code prefix it already carries
/// (`connection_failed: ...`); every other failure keeps its own text, which
/// names the host, the login or the object and is worth showing as it arrived.
fn humanize_error(msg: &str) -> String {
    if !is_certificate_failure(msg) {
        return msg.to_string();
    }
    match msg.split_once(':') {
        Some((code, _)) => format!("{code}: {CERT_FAILURE_TEXT}"),
        None => CERT_FAILURE_TEXT.to_string(),
    }
}

/// The `(code, message)` form of [`humanize_error`]: the code is the
/// machine-readable half and never changes, only the message does.
fn humanize_pair((code, msg): (String, String)) -> (String, String) {
    if is_certificate_failure(&msg) {
        (code, CERT_FAILURE_TEXT.to_string())
    } else {
        (code, msg)
    }
}

fn worker_loop(rx: Receiver<DbReq>, idle: Arc<Mutex<PoolIdleFn>>, health: Arc<Mutex<PoolHealth>>) {
    let rt = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(rt) => rt,
        Err(e) => {
            log::error!("REEV_DB worker runtime failed: {e}");
            return;
        }
    };
    // Up to POOL_CAP warm connections, keyed by profile fingerprint (incl. updatedAt, so every save
    // reconnects). The idle window is read from settings at every check, never cached at startup.
    let mut pool = Pool::new(idle);
    for req in rx {
        match req {
            DbReq::Test { cfg, resp } => {
                let mut out = rt.block_on(test_connection(cfg));
                // The raw text stays inside test_connection: the TLS guard test drives it
                // directly and must still see the platform-store sentence when the root
                // selection regresses, so only the copy that leaves the module is rewritten.
                out.error = out.error.map(|e| humanize_error(&e));
                let _ = resp.send(out);
            }
            DbReq::DropAll => {
                pool.clear();
            }
            DbReq::Warm { fingerprint, cfg, resp } => {
                let out = rt.block_on(async {
                    match pooled_client(&mut pool, &fingerprint, &cfg, &health).await {
                        Ok(c) => {
                            pool.put(fingerprint, c);
                            Ok(())
                        }
                        Err(e) => Err(e),
                    }
                });
                let _ = resp.send(out.map_err(humanize_pair));
            }
            DbReq::Query { fingerprint, cfg, sql, resp } => {
                let out = rt.block_on(async {
                    let mut client = match pooled_client(&mut pool, &fingerprint, &cfg, &health).await {
                        Ok(c) => c,
                        Err(e) => return Err(e),
                    };
                    let (r, poisoned) = run_query(&mut client, &sql, QUERY_CAPS).await;
                    if !poisoned {
                        pool.put(fingerprint, client);
                    }
                    r
                });
                let _ = resp.send(out.map_err(humanize_pair));
            }
            DbReq::QueryMeta { fingerprint, cfg, sql, resp } => {
                let out = rt.block_on(async {
                    let mut client = match pooled_client(&mut pool, &fingerprint, &cfg, &health).await {
                        Ok(c) => c,
                        Err(e) => return Err(e),
                    };
                    let (r, poisoned) = run_query(&mut client, &sql, META_CAPS).await;
                    if !poisoned {
                        pool.put(fingerprint, client);
                    }
                    r
                });
                let _ = resp.send(out.map_err(humanize_pair));
            }
            DbReq::Schema { fingerprint, cfg, resp } => {
                let out = rt.block_on(async {
                    let mut client = match pooled_client(&mut pool, &fingerprint, &cfg, &health).await {
                        Ok(c) => c,
                        Err(e) => return Err(e),
                    };
                    let (r, poisoned) = run_schema(&mut client).await;
                    if !poisoned {
                        pool.put(fingerprint, client);
                    }
                    r
                });
                let _ = resp.send(out.map_err(humanize_pair));
            }
            DbReq::PQuery { fingerprint, cfg, sql, params, resp } => {
                let out = rt.block_on(async {
                    let mut client = match pooled_client(&mut pool, &fingerprint, &cfg, &health).await {
                        Ok(c) => c,
                        Err(e) => return Err(e),
                    };
                    let (r, poisoned) = run_pquery(&mut client, &sql, &params).await;
                    if !poisoned {
                        pool.put(fingerprint, client);
                    }
                    r
                });
                let _ = resp.send(out.map_err(humanize_pair));
            }
        }
    }
}

/// Reuse the warm connection for this fingerprint, or open one. The idle window is read here, on every
/// call, so a change in Settings lands on the next request instead of at the next restart. The health
/// cell is what the tools' refusal text reports: a connect that fails names its cause there, and the
/// next successful connect clears it.
/// The cause the tools' refusal text reports. `reev-android/src/inproc.rs` reads
/// this cell into `DbPortState::PoolDown(why)`, so it is a second surface where
/// the TLS library's own sentence could reach a user. Humanised here for the
/// same reason the send sites are: one failure, one story, whichever surface
/// shows it.
fn health_down(e: &(String, String)) -> PoolHealth {
    // The cell holds the message only, the way it did before, so it is the pair's
    // message half that is humanised - `humanize_error` would read a bare TLS
    // sentence as a code prefix and produce "invalid peer certificate: <sentence>".
    PoolHealth::Down(humanize_pair((e.0.clone(), e.1.clone())).1)
}

async fn pooled_client(pool: &mut Pool, fingerprint: &str, cfg: &ConnCfg, health: &Arc<Mutex<PoolHealth>>) -> Result<PooledClient, (String, String)> {
    pool.trim();
    if let Some(c) = pool.take(fingerprint) {
        return Ok(c);
    }
    match connect_client(cfg).await {
        Ok(c) => {
            *health.lock().unwrap_or_else(|e| e.into_inner()) = PoolHealth::Up;
            Ok(c)
        }
        Err(e) => {
            *health.lock().unwrap_or_else(|e| e.into_inner()) = health_down(&e);
            Err(e)
        }
    }
}

fn tiberius_config(cfg: &ConnCfg) -> tiberius::Config {
    let mut c = tiberius::Config::new();
    c.host(&cfg.host);
    c.port(cfg.port);
    c.database(&cfg.database);
    c.authentication(tiberius::AuthMethod::sql_server(&cfg.username, &cfg.password));
    c.application_name("Reev 2P Mode");
    if cfg.encrypt {
        // Validated TLS against the bundled Mozilla roots, never the platform store. tiberius defaults to
        // `RootSource::Native` (rustls-native-certs), and Android has no /etc/ssl/certs for it to read: the store
        // comes back empty and tiberius fails closed with "no usable CA certificates found in the platform trust
        // store" before a byte of TLS is exchanged. That is every encrypted SQL Server connection on the phone.
        // The `rustls-webpki-roots` feature is already compiled in (Cargo.toml); this call is the per-connection
        // opt-in that actually selects those roots.
        c.encryption(tiberius::EncryptionLevel::Required);
        c.trust_webpki_roots();
    } else {
        // Reference semantics: encrypt=false still encrypts but trusts the server certificate.
        c.encryption(tiberius::EncryptionLevel::On);
        c.trust_cert();
    }
    c
}

async fn test_connection(cfg: ConnCfg) -> TestOutcome {
    use tokio_util::compat::TokioAsyncWriteCompatExt;
    let t0 = Instant::now();
    let addr = (cfg.host.as_str(), cfg.port);
    let tcp = match tokio::time::timeout(CONNECT_TIMEOUT, tokio::net::TcpStream::connect(addr)).await {
        Ok(Ok(t)) => t,
        Ok(Err(e)) => {
            return TestOutcome { ok: false, latency_ms: None, server_version: None, error: Some(format!("connection_failed: {e}")) };
        }
        Err(_) => {
            return TestOutcome { ok: false, latency_ms: None, server_version: None, error: Some("query_timeout: TCP connect exceeded 15s".into()) };
        }
    };
    let _ = tcp.set_nodelay(true);
    let config = tiberius_config(&cfg);
    let connect = tiberius::Client::connect(config, tcp.compat_write());
    let mut client = match tokio::time::timeout(LOGIN_AND_QUERY_TIMEOUT, connect).await {
        Ok(Ok(c)) => c,
        Ok(Err(e)) => {
            return TestOutcome { ok: false, latency_ms: None, server_version: None, error: Some(format!("connection_failed: login: {e}")) };
        }
        Err(_) => {
            return TestOutcome { ok: false, latency_ms: None, server_version: None, error: Some("query_timeout: login exceeded 15s".into()) };
        }
    };
    let q = tokio::time::timeout(LOGIN_AND_QUERY_TIMEOUT, client.simple_query("SELECT @@VERSION")).await;
    match q {
        Ok(Ok(stream)) => match stream.into_first_result().await {
            Ok(rows) => {
                let version = rows.first().and_then(|r| r.get::<&str, usize>(0)).map(|s| s.to_string());
                TestOutcome { ok: true, latency_ms: Some(t0.elapsed().as_millis() as u64), server_version: version, error: None }
            }
            Err(e) => TestOutcome { ok: false, latency_ms: None, server_version: None, error: Some(format!("query_failed: {e}")) },
        },
        Ok(Err(e)) => TestOutcome { ok: false, latency_ms: None, server_version: None, error: Some(format!("query_failed: {e}")) },
        Err(_) => TestOutcome { ok: false, latency_ms: None, server_version: None, error: Some("query_timeout: version query exceeded 15s".into()) },
    }
}

/// The credential-store key the 2P database password lives under. One key, one secret: the store is the only
/// place a password is written, and the plaintext `db-secret` file is only ever read during the migration.
pub const SECRET_CRED_KEY: &str = "db-profile.secret";

pub struct DbProfileService {
    root: PathBuf,
    /// The app's encrypted credential store. The 2P password lives here, encrypted at rest with the app key,
    /// never in a plaintext file. It is the same store the provider credentials use, so there is one writer
    /// and one lock over the file.
    credentials: Arc<CredentialService>,
    worker: Mutex<Option<std::sync::mpsc::Sender<DbReq>>>,
    /// The idle window source (settings), shared with the worker: the worker asks it at every check, so a
    /// value written after the worker started is the one in force.
    pool_idle: Arc<Mutex<PoolIdleFn>>,
    /// Last known state of the warm connection, shared with the worker and read by the tools' refusal text.
    pool_health: Arc<Mutex<PoolHealth>>,
    /// Domain catalog cache (reference: 60s TTL, invalidated when the profile changes).
    domain_cache: Mutex<Option<(Instant, Vec<crate::db_domain::DbDomainTable>, String)>>,
    /// Arabic dictionary cache (reference: one read per profile lifecycle, 300s TTL).
    meta_cache: Mutex<Option<(Instant, String, crate::db_meta::DbTranslationContext)>>,
}

impl DbProfileService {
    pub fn new(root: PathBuf, credentials: Arc<CredentialService>) -> Self {
        let svc = DbProfileService {
            root,
            credentials,
            worker: Mutex::new(None),
            pool_idle: Arc::new(Mutex::new(default_idle())),
            pool_health: Arc::new(Mutex::new(PoolHealth::default())),
            domain_cache: Mutex::new(None),
            meta_cache: Mutex::new(None),
        };
        // One-time: move a plaintext db-secret into the encrypted store. Idempotent, cheap when there is nothing
        // to do, and it never deletes the plaintext until the store has been read back and compared.
        svc.migrate_secret();
        svc
    }

    /// Point the pool at the settings file's live value. Safe to call before the worker exists (the worker
    /// picks the source up when it spawns) and after it (the worker holds the same cell).
    pub fn set_pool_idle(&self, f: PoolIdleFn) {
        *self.pool_idle.lock().unwrap_or_else(|e| e.into_inner()) = f;
    }

    /// What the warm connection is doing right now: the named cause behind a refusal.
    pub fn pool_health(&self) -> PoolHealth {
        self.pool_health.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Close every warm connection (reference `invalidateDbPool`). Fire-and-forget on the worker channel: the
    /// queue is FIFO, so the drop lands before any request posted after it, and save/clear stay synchronous.
    /// A pool that outlived its profile would be a live session on a server the user no longer points at.
    fn drop_pools(&self) {
        if let Some(tx) = self.worker.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            let _ = tx.send(DbReq::DropAll);
        }
        *self.pool_health.lock().unwrap_or_else(|e| e.into_inner()) = PoolHealth::Untried;
    }

    /// Open the pool for the active profile now, at app start, so the first DbQuery does not pay TCP + TLS +
    /// login inside a turn. Best-effort and never fatal: with no profile or no secret there is nothing to
    /// open, and a server that is down leaves `pool_health` saying so, which is exactly what the tools
    /// report. `None` = nothing to warm.
    pub fn warm(&self) -> Option<Result<(), (String, String)>> {
        let profile = self.read_profile()?;
        if !self.secret_ready() {
            return None;
        }
        // `resolve_conn` refuses an empty password, so a secret that vanished between the check above and the read
        // lands here as None: nothing to warm, and no login attempted with an empty password. The tools then report
        // NoSecret, because `secret_ready()` is false by the time they ask.
        let cfg = self.resolve_conn(None).ok()?;
        let fingerprint = profile_fingerprint(&cfg, &profile);
        let (rtx, rrx) = std::sync::mpsc::sync_channel(1);
        if self.worker_tx().send(DbReq::Warm { fingerprint, cfg, resp: rtx }).is_err() {
            return Some(Err(("db_unavailable".into(), "db worker unavailable".into())));
        }
        Some(match rrx.recv_timeout(WATCHDOG) {
            Ok(r) => r,
            Err(_) => Err(("query_timeout".into(), "startup connect exceeded the watchdog".into())),
        })
    }

    fn worker_tx(&self) -> std::sync::mpsc::Sender<DbReq> {
        let mut g = self.worker.lock().unwrap_or_else(|e| e.into_inner());
        g.get_or_insert_with(|| {
            let (tx, rx) = std::sync::mpsc::channel::<DbReq>();
            let idle = self.pool_idle.clone();
            let health = self.pool_health.clone();
            std::thread::Builder::new()
                .name("db-profile-worker".into())
                .spawn(move || worker_loop(rx, idle, health))
                .expect("spawn db-profile-worker");
            tx
        })
        .clone()
    }

    fn read_profile(&self) -> Option<Value> {
        let raw = std::fs::read(profile_file(&self.root)).ok()?;
        let v: Value = serde_json::from_slice(&raw).ok()?;
        // Schema check: the file is unusable without the core fields (reference profileFile flag).
        let o = v.as_object()?;
        for k in ["host", "username", "database"] {
            if o.get(k).and_then(|x| x.as_str()).unwrap_or("").is_empty() {
                return None;
            }
        }
        o.get("port")?.as_u64()?;
        o.get("encrypt")?.as_bool()?;
        Some(v)
    }

    /// One-time migration of the plaintext `db-secret` into the encrypted credential store.
    ///
    /// The order is the whole safety argument: write, read back, compare, and only then delete the plaintext. A
    /// crash after the write leaves both copies and the next start repeats the same sequence; a failed read-back
    /// keeps both and says so, because guessing which copy is current is how a password is lost.
    fn migrate_secret(&self) {
        let path = secret_file(&self.root);
        let Ok(raw) = std::fs::read_to_string(&path) else { return };
        if raw.is_empty() {
            let _ = std::fs::remove_file(&path);
            return;
        }
        match self.credentials.load(SECRET_CRED_KEY) {
            Ok(Some(existing)) => {
                // The store is authoritative. Drop the plaintext only when it holds the same password; a copy
                // that differs is left alone and reported, never deleted on a guess.
                if existing == raw {
                    let _ = std::fs::remove_file(&path);
                } else {
                    log::warn!("REEV_DB secret migration: db-secret differs from the credential store; keeping both");
                }
                return;
            }
            Ok(None) => {}
            Err(e) => {
                log::warn!("REEV_DB secret migration: the credential store is unreadable ({e}); keeping db-secret");
                return;
            }
        }
        if let Err(e) = self.credentials.save(SECRET_CRED_KEY, &raw) {
            log::warn!("REEV_DB secret migration: could not write the credential store ({e}); keeping db-secret");
            return;
        }
        match self.credentials.load(SECRET_CRED_KEY) {
            Ok(Some(back)) if back == raw => {
                let _ = std::fs::remove_file(&path);
            }
            _ => log::warn!("REEV_DB secret migration: the store did not read back what was written; keeping db-secret"),
        }
    }

    /// The stored password, in the order the design fixed: the credential store first, the plaintext file only
    /// when the store has no entry at all (the migration window). An unreadable store is an error, never "no
    /// secret", so a refusal can say the password could not be read instead of asking the user to retype it with
    /// no stated reason.
    fn stored_secret(&self) -> Result<Option<String>, ServiceError> {
        match self.credentials.load(SECRET_CRED_KEY)? {
            Some(v) => Ok(Some(v)),
            None => Ok(std::fs::read_to_string(secret_file(&self.root)).ok().filter(|s| !s.is_empty())),
        }
    }

    fn secret_ready(&self) -> bool {
        matches!(self.stored_secret(), Ok(Some(s)) if !s.is_empty())
    }

    fn availability(&self, profile: Option<&Value>) -> Value {
        let profile_file = profile.is_some();
        let secret = self.stored_secret();
        let secret_ready = matches!(secret, Ok(Some(ref s)) if !s.is_empty());
        let mut out = json!({
            "profileFile": profile_file,
            "secretReady": secret_ready,
            "available": profile_file && secret_ready,
            // Reference: the section is visible only inside the APK (local server on Android).
            "visible": cfg!(target_os = "android"),
        });
        // The cause, when there is one, so the tools can say "could not be read" instead of "missing".
        if let Err(e) = secret {
            out["secretFault"] = json!("credential_unreadable");
            out["secretDetail"] = json!(e.to_string());
        }
        out
    }

    fn read_status(&self) -> Value {
        std::fs::read(status_file(&self.root))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .unwrap_or(Value::Null)
    }

    fn write_status(&self, v: &Value) -> ServiceResult<()> {
        atomic_write(&status_file(&self.root), serde_json::to_string_pretty(v).unwrap_or_default().as_bytes(), true)
    }

    /// The full bundle the settings section reads (`db-profile get`). Never carries the password.
    pub fn bundle(&self) -> Value {
        let profile = self.read_profile();
        let prompt = std::fs::read_to_string(system_prompt_file(&self.root)).unwrap_or_default();
        json!({
            "profile": profile.clone().unwrap_or(Value::Null),
            "systemPrompt": prompt,
            "availability": self.availability(profile.as_ref()),
            "lastTest": self.read_status(),
        })
    }

    /// What the 2P system-prompt section needs (reference `REEV_DB_QUERY_CONTEXT`: no secret). None unless the mode is
    /// actually usable (valid profile file + secret), because the reference injects the context only when it enables
    /// the mode. Read from disk on every call so a saved change reaches the next request.
    pub fn prompt_context(&self) -> Option<DbPromptContext> {
        let p = self.read_profile()?;
        if !self.secret_ready() {
            return None;
        }
        Some(DbPromptContext {
            engine: p["engine"].as_str().unwrap_or("mssql").to_string(),
            host: p["host"].as_str()?.to_string(),
            port: u16::try_from(p["port"].as_u64()?).ok()?,
            database: p["database"].as_str()?.to_string(),
            custom_system_prompt: std::fs::read_to_string(system_prompt_file(&self.root)).unwrap_or_default(),
        })
    }

    /// `db-profile save`: validate, persist public fields (+ secret/prompt when supplied); the
    /// next query reconnects (the worker holds no client across saves today). Returns the bundle.
    pub fn save(&self, input: &Value) -> ServiceResult<Value> {
        const KEYS: [&str; 8] = ["engine", "host", "port", "username", "password", "database", "encrypt", "systemPrompt"];
        let o = input.as_object().ok_or_else(|| ServiceError::Invalid("profile must be an object".into()))?;
        // Unknown keys are rejected loudly: a client typo must never land silently.
        for k in o.keys() {
            if !KEYS.contains(&k.as_str()) {
                return Err(ServiceError::Invalid(format!("unknown db-profile key {k:?}")));
            }
        }
        let get = |k: &str| o.get(k).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        if get("engine") != "mssql" {
            return Err(ServiceError::Invalid("engine must be \"mssql\"".into()));
        }
        let (host, username, database) = (get("host"), get("username"), get("database"));
        if host.is_empty() || username.is_empty() || database.is_empty() {
            return Err(ServiceError::Invalid("host, username and database are required".into()));
        }
        let port = o.get("port").and_then(|v| v.as_u64()).filter(|p| (1..=65535).contains(p)).ok_or_else(|| ServiceError::Invalid("port must be 1-65535".into()))? as u16;
        let encrypt = o.get("encrypt").and_then(|v| v.as_bool()).ok_or_else(|| ServiceError::Invalid("encrypt must be boolean".into()))?;
        let password = o.get("password").and_then(|v| v.as_str()).unwrap_or("");
        let system_prompt = o.get("systemPrompt").and_then(|v| v.as_str());
        if let Some(p) = system_prompt {
            if p.encode_utf16().count() > MAX_SYSTEM_PROMPT {
                return Err(ServiceError::Invalid("systemPrompt too long (max 20000 chars)".into()));
            }
        }
        let _ = std::fs::create_dir_all(&self.root);
        let profile = json!({
            "version": 1,
            "engine": "mssql",
            "host": host,
            "port": port,
            "username": username,
            "database": database,
            "encrypt": encrypt,
            "applicationName": "Reev 2P Mode",
            "updatedAt": iso_now(),
        });
        atomic_write(&profile_file(&self.root), serde_json::to_string_pretty(&profile).unwrap_or_default().as_bytes(), true)?;
        // The password goes to the encrypted credential store, never to a plaintext file. Absence keeps the
        // current secret, exactly as before. A legacy plaintext copy is removed after a successful write, so a
        // stale file cannot survive a password change.
        if !password.is_empty() {
            self.credentials.save(SECRET_CRED_KEY, password)?;
            let _ = std::fs::remove_file(secret_file(&self.root));
        }
        if let Some(p) = system_prompt {
            atomic_write(&system_prompt_file(&self.root), p.as_bytes(), true)?;
        }
        // A saved profile may point at a different database: the domain catalog cache is stale.
        self.invalidate_domain_cache();
        // Every saved field can change what the pool points at, and `updatedAt` in the fingerprint only makes the
        // NEXT request open a new connection - it does not close the old one. Close it here so a session on the
        // previous server cannot outlive the edit.
        self.drop_pools();
        Ok(self.bundle())
    }

    pub fn clear(&self) -> ServiceResult<Value> {
        for p in [profile_file(&self.root), secret_file(&self.root), status_file(&self.root), system_prompt_file(&self.root)] {
            match std::fs::remove_file(&p) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(ServiceError::Io(e)),
            }
        }
        // The password lives in the encrypted store now: clear it there too, or re-configuring would silently
        // inherit the password of the profile the user just deleted.
        let _ = self.credentials.delete(SECRET_CRED_KEY);
        self.invalidate_domain_cache();
        // The profile is gone: nothing warm can belong to it.
        self.drop_pools();
        Ok(json!({"ok": true}))
    }

    fn resolve_conn(&self, overrides: Option<&Value>) -> ServiceResult<ConnCfg> {
        let profile = self.read_profile().ok_or_else(|| ServiceError::NotFound("db_profile_missing: configure the 2P profile first".into()))?;
        let ov = overrides.and_then(|v| v.as_object());
        let pick = |k: &str| -> String {
            ov.and_then(|m| m.get(k)).and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(String::from)
                .unwrap_or_else(|| profile[k].as_str().unwrap_or("").to_string())
        };
        let port = ov.and_then(|m| m.get("port")).and_then(|v| v.as_u64()).filter(|p| (1..=65535).contains(p))
            .unwrap_or_else(|| profile["port"].as_u64().unwrap_or(1433)) as u16;
        let encrypt = ov.and_then(|m| m.get("encrypt")).and_then(|v| v.as_bool())
            .unwrap_or_else(|| profile["encrypt"].as_bool().unwrap_or(false));
        let password = match ov.and_then(|m| m.get("password")).and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
            Some(p) => p.to_string(),
            None => self.stored_secret()?.unwrap_or_default(),
        };
        // A resolved-empty password is not a connection to attempt. `secret_ready()` above is a metadata length
        // check and the read happens here, so a secret deleted or emptied in between used to fall through to
        // `unwrap_or_default()` and attempt a login with an empty password. Against a real SQL Server that counts
        // toward the lockout policy and lands in the DBA's audit log, on a machine we do not own. Refuse it here,
        // where every path that builds a connection passes: warm, the query paths, and Test.
        if password.is_empty() {
            return Err(ServiceError::NotFound(
                "db_secret_missing: the 2P database password is not saved - enter it in Settings -> Remote Database (2P Mode)".into(),
            ));
        }
        Ok(ConnCfg { host: pick("host"), port, username: pick("username"), password, database: pick("database"), encrypt })
    }

    /// `db-profile test`: connect + `SELECT @@VERSION`; persist and return lastTest.
    pub fn test(&self, overrides: Option<&Value>) -> ServiceResult<Value> {
        let cfg = self.resolve_conn(overrides)?;
        let tx = self.worker_tx();
        let (rtx, rrx) = std::sync::mpsc::sync_channel::<TestOutcome>(1);
        if tx.send(DbReq::Test { cfg, resp: rtx }).is_err() {
            return Err(ServiceError::Network("db_unavailable: db worker unavailable".into()));
        }
        let out = match rrx.recv_timeout(WATCHDOG) {
            Ok(o) => o,
            Err(_) => TestOutcome { ok: false, latency_ms: None, server_version: None, error: Some("query_timeout: connection test exceeded the watchdog".into()) },
        };
        let last = json!({
            "ok": out.ok,
            "latencyMs": out.latency_ms,
            "serverVersion": out.server_version,
            "error": out.error,
            "at": iso_now(),
        });
        self.write_status(&last)?;
        Ok(last)
    }

    /// Channel dispatch (called from rpc.rs).
    pub fn dispatch(&self, method: &str, a: &[Value]) -> ServiceResult<Value> {
        match method {
            "get" => Ok(self.bundle()),
            "save" => self.save(a.first().ok_or_else(|| ServiceError::Invalid("missing argument 0".into()))?),
            "clear" => self.clear(),
            "test" => self.test(a.first().filter(|v| !v.is_null())),
            m => Err(ServiceError::UnknownMethod(format!("db-profile.{m}"))),
        }
    }

    /// The Arabic dictionary (Meta.DataDictionary), read once per profile lifecycle and cached for
    /// 300s. SOFT failure by design: a missing Meta schema or a failed read returns None and the
    /// tools keep working with raw values - they never claim a translation happened.
    pub fn dictionary(&self) -> Option<crate::db_meta::DbTranslationContext> {
        let profile = self.read_profile()?;
        if !self.secret_ready() {
            return None;
        }
        let cfg = self.resolve_conn(None).ok()?;
        let fingerprint = profile_fingerprint(&cfg, &profile);
        {
            let g = self.meta_cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((at, cached_fp, ctx)) = g.as_ref() {
                if cached_fp == &fingerprint && at.elapsed() < META_TTL {
                    return Some(ctx.clone());
                }
            }
        }
        let read = match self.meta_query(crate::db_meta::DICTIONARY_SQL) {
            Ok(v) => v,
            Err((code, message)) => {
                // Declared, not silent: the tools render raw values and say nothing was translated.
                log::warn!("REEV_DB dictionary unavailable ({code}): {message}");
                return None;
            }
        };
        let rows = read["rows"].as_array().cloned().unwrap_or_default();
        if rows.is_empty() {
            log::info!("REEV_DB dictionary empty - enum columns stay raw");
            return None;
        }
        let ctx = crate::db_meta::build_context(&rows);
        *self.meta_cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), fingerprint, ctx.clone()));
        Some(ctx)
    }

    // ---- DbQueryPort backing (called by the reev-android adapter; errors are (code, message)) ----

    /// availability.available: profile file valid + secret present.
    pub fn db_available(&self) -> bool {
        let p = self.read_profile();
        self.availability(p.as_ref())["available"] == true
    }

    fn pooled_req(&self, make: impl FnOnce(String, ConnCfg, SyncSender<Result<Value, (String, String)>>) -> DbReq) -> Result<Value, (String, String)> {
        let profile = self.read_profile().ok_or_else(|| ("db_profile_missing".into(), "configure the 2P profile first".into()))?;
        if !self.secret_ready() {
            return Err(("db_unavailable".into(), "the 2P database secret is missing - re-enter the password in Settings".into()));
        }
        let cfg = self.resolve_conn(None).map_err(|e| ("db_profile_missing".into(), e.to_string()))?;
        // updatedAt is in the fingerprint: every save reconnects (reference invalidateDbPool).
        let fingerprint = profile_fingerprint(&cfg, &profile);
        let (rtx, rrx) = std::sync::mpsc::sync_channel(1);
        if self.worker_tx().send(make(fingerprint, cfg, rtx)).is_err() {
            return Err(("db_unavailable".into(), "db worker unavailable".into()));
        }
        match rrx.recv_timeout(WATCHDOG) {
            Ok(r) => r,
            Err(_) => Err(("query_timeout".into(), "request exceeded the watchdog".into())),
        }
    }

    /// Read-only SELECT with the reference caps. Write/DDL is rejected before any network work.
    pub fn query(&self, sql: &str) -> Result<Value, (String, String)> {
        if let Err(kw) = assert_read_only(sql) {
            // Reference wording, verbatim (packages/server/src/dbQueryService.ts:275-283): a model
            // that has seen the reference behaves the same against us, and the code is the one it
            // acts on.
            return Err(("read_only_violation".into(), format!("write/DDL keyword \"{kw}\" is not allowed — the database connection is read-only (2P Mode)")));
        }
        self.pooled_req(|fingerprint, cfg, resp| DbReq::Query { fingerprint, cfg, sql: sql.to_string(), resp })
    }

    /// Read-only meta query with the wider row/char caps (dictionary, business rules).
    pub fn meta_query(&self, sql: &str) -> Result<Value, (String, String)> {
        if let Err(kw) = assert_read_only(sql) {
            return Err(("read_only_violation".into(), format!("write/DDL keyword \"{kw}\" is not allowed — the database connection is read-only (2P Mode)")));
        }
        self.pooled_req(|fingerprint, cfg, resp| DbReq::QueryMeta { fingerprint, cfg, sql: sql.to_string(), resp })
    }

    /// Catalog summary: every user table with columns, types, nullability, PK flags.
    pub fn schema(&self, _scope: Option<&str>) -> Result<Value, (String, String)> {
        self.pooled_req(|fingerprint, cfg, resp| DbReq::Schema { fingerprint, cfg, resp })
    }
}

// ---------------------------------------------------------------- 2P query path (o143)
//
// Reference: packages/server/src/dbQueryService.ts. The pool is a single reusable connection on
// the worker thread (the worker serializes requests; a chat is not OLTP - the reference pool's
// max 3 exists for concurrent HTTP requests, which the single-worker channel already serializes).
// The pool key is the profile fingerprint INCLUDING updatedAt, so every save reconnects.

const MAX_ROWS: usize = 200;
const MAX_RESULT_CHARS: usize = 64 * 1024;
/// Row/char caps for one result set. A query page is 200 rows / 64KB; the meta reads (dictionary,
/// business rules) legitimately return more - the dictionary is thousands of rows and the rules
/// are budgeted at 60KB by the service - so they get their own generous cap, still declared.
#[derive(Clone, Copy)]
struct Caps {
    rows: usize,
    chars: usize,
}
const QUERY_CAPS: Caps = Caps { rows: MAX_ROWS, chars: MAX_RESULT_CHARS };
const META_CAPS: Caps = Caps { rows: 5_000, chars: 2 * 1024 * 1024 };
/// Capacity of the warm pool. The reference's number (dbQueryService.ts `max: 3`); here the worker
/// serializes requests, so the extra entries serve the profiles a user switches between, not concurrency.
pub const POOL_CAP: usize = 3;
/// Idle window default: 1.5 h (Ahmed, 2026-12-06). Every value below is a fallback only - the window in
/// force is whatever the settings source answers at the moment of the check.
pub const POOL_IDLE_DEFAULT: Duration = Duration::from_secs(90 * 60);
/// Floor for a configured window. A shorter one would reconnect on nearly every request and cost more
/// than the pool saves. "Close at once" is deliberately not expressible: the settings rule maps 0 to
/// `None` (never close by age), so a 0 can never turn the pool into a reconnect-per-query.
pub const POOL_IDLE_FLOOR: Duration = Duration::from_secs(60);

/// The idle window in force, read fresh on each check. `None` = never close by age.
pub type PoolIdleFn = Arc<dyn Fn() -> Option<Duration> + Send + Sync>;

/// The source used until the host points the service at the settings file: the 90-minute default, stated in one
/// place so a host that never calls `set_pool_idle` still gets the decided value instead of an unbounded pool.
fn default_idle() -> PoolIdleFn {
    Arc::new(|| Some(POOL_IDLE_DEFAULT))
}

/// What the warm connection is doing, for the tools' refusal text. `Untried` is not a failure: the
/// pool opens lazily on the first request when nothing warmed it at startup.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum PoolHealth {
    #[default]
    Untried,
    Up,
    Down(String),
}
/// Dictionary cache TTL (reference dbMetaService: 300s).
const META_TTL: Duration = Duration::from_secs(300);

/// Pool/cache key: the connection fields plus the profile's updatedAt, so every save reconnects
/// and re-reads the dictionary.
fn profile_fingerprint(cfg: &ConnCfg, profile: &Value) -> String {
    format!(
        "{}|{}|{}|{}|{}|{}",
        cfg.host,
        cfg.port,
        cfg.username,
        cfg.database,
        cfg.encrypt,
        profile["updatedAt"].as_str().unwrap_or("")
    )
}

/// Reference FORBIDDEN_SQL_KEYWORDS (dbQueryService.ts) - the port, including the sp_/xp_
/// prefix convention and the comment/quote stripping before matching.
const FORBIDDEN_SQL_KEYWORDS: [&str; 26] = [
    "insert", "update", "delete", "merge", "drop", "alter", "create", "truncate", "exec", "execute", "grant", "revoke", "deny",
    "backup", "restore", "sp_", "xp_", "shutdown", "begin tran", "commit", "rollback", "dbcc", "bulk insert", "openrowset",
    "openquery", "opendatasource",
];

/// Strip -- line comments, /* */ blocks and '...' string bodies (with '' escapes), lowercase.
/// Without this "select -- drop" is refused falsely and "update" inside a string passes.
fn strip_sql(sql: &str) -> String {
    let cs: Vec<char> = sql.chars().collect();
    let mut out = String::with_capacity(cs.len());
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c == '-' && i + 1 < cs.len() && cs[i + 1] == '-' {
            while i < cs.len() && cs[i] != '\n' {
                i += 1;
            }
            out.push(' ');
        } else if c == '/' && i + 1 < cs.len() && cs[i + 1] == '*' {
            i += 2;
            while i + 1 < cs.len() && !(cs[i] == '*' && cs[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(cs.len());
            out.push(' ');
        } else if c == '\'' {
            i += 1;
            while i < cs.len() {
                if cs[i] == '\'' {
                    if i + 1 < cs.len() && cs[i + 1] == '\'' {
                        i += 2;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            i = (i + 1).min(cs.len());
            out.push_str("''");
        } else {
            out.push(c.to_ascii_lowercase());
            i += 1;
        }
    }
    out
}

fn word_boundary_match(hay: &str, word: &str) -> bool {
    // \b<word>\b where the word may contain a space (matched as \s+); a trailing "_" means
    // prefix match of identifiers (\bsp[a-z0-9_]*).
    let pattern = if let Some(stem) = word.strip_suffix('_') {
        format!(r"\b{}[a-z0-9_]*", regex::escape(stem))
    } else {
        let body = word.split(' ').map(regex::escape).collect::<Vec<_>>().join(r"\s+");
        format!(r"\b{}\b", body)
    };
    regex::Regex::new(&pattern).map(|r| r.is_match(hay)).unwrap_or(false)
}

/// Read-only enforcement (reference assertReadOnlyQuery). Err carries the offending keyword.
pub fn assert_read_only(sql: &str) -> Result<(), String> {
    let stripped = strip_sql(sql);
    for kw in FORBIDDEN_SQL_KEYWORDS {
        if word_boundary_match(&stripped, kw) {
            return Err(kw.to_string());
        }
    }
    Ok(())
}

fn civil(days_from_epoch: i64) -> (i64, u32, u32) {
    let z = days_from_epoch + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, mo) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    (if mo <= 2 { y + 1 } else { y }, mo as u32, d as u32)
}

fn fmt_hms(total_secs: u64, millis: u32) -> String {
    let (h, m, s) = (total_secs / 3600, (total_secs % 3600) / 60, total_secs % 60);
    if millis > 0 {
        format!("{h:02}:{m:02}:{s:02}.{millis:03}")
    } else {
        format!("{h:02}:{m:02}:{s:02}")
    }
}

/// TDS date/time types without a chrono dep. Date: days since 0001-01-01; DateTime: days since
/// 1900-01-01 + 1/300s fragments; SmallDateTime: days + minute fragments; Time: 10^-scale s.
fn fmt_date(days_since_0001: i64) -> String {
    let (y, mo, d) = civil(days_since_0001 - 719_162);
    format!("{y:04}-{mo:02}-{d:02}")
}

fn fmt_time(increments: u64, scale: u8) -> String {
    let scale = scale.min(7) as u32;
    let unit = 10u64.pow(scale);
    let secs = increments / unit;
    let frac = increments % unit;
    let millis = (frac as u128 * 1000 / unit as u128) as u32;
    fmt_hms(secs, millis)
}

fn fmt_datetime(days_since_1900: i64, secs: u64, millis: u32) -> String {
    let (y, mo, d) = civil(days_since_1900 - 25_567);
    format!("{y:04}-{mo:02}-{d:02} {}", fmt_hms(secs, millis))
}

fn serialize_cell(cd: &tiberius::ColumnData) -> Value {
    use tiberius::ColumnData as C;
    match cd {
        C::U8(v) => v.map(|n| json!(n)).unwrap_or(Value::Null),
        C::I16(v) => v.map(|n| json!(n)).unwrap_or(Value::Null),
        C::I32(v) => v.map(|n| json!(n)).unwrap_or(Value::Null),
        C::I64(v) => v.map(|n| json!(n)).unwrap_or(Value::Null),
        C::F32(v) => v.and_then(|f| if f.is_finite() { Some(json!(f)) } else { None }).unwrap_or(Value::Null),
        C::F64(v) => v.and_then(|f| if f.is_finite() { Some(json!(f)) } else { None }).unwrap_or(Value::Null),
        C::Bit(v) => v.map(|b| json!(b)).unwrap_or(Value::Null),
        C::String(v) => v.as_ref().map(|s| json!(s.as_ref())).unwrap_or(Value::Null),
        C::Guid(v) => v.map(|g| json!(g.to_string())).unwrap_or(Value::Null),
        C::Binary(v) => v.as_ref().map(|b| json!(base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b.as_ref()))).unwrap_or(Value::Null),
        // Exact decimal as string: an f64 conversion would lose precision silently.
        C::Numeric(v) => v.as_ref().map(|n| json!(n.to_string())).unwrap_or(Value::Null),
        C::Xml(v) => v.as_ref().map(|x| json!(x.as_ref().to_string())).unwrap_or(Value::Null),
        C::DateTime(v) => v
            .map(|dt| {
                let secs = (dt.seconds_fragments() / 300) as u64;
                let millis = ((dt.seconds_fragments() % 300) as u64 * 1000 / 300) as u32;
                json!(fmt_datetime(dt.days() as i64, secs, millis))
            })
            .unwrap_or(Value::Null),
        C::SmallDateTime(v) => v
            .map(|dt| {
                let secs = (dt.seconds_fragments() / 300) as u64;
                let millis = ((dt.seconds_fragments() % 300) as u64 * 1000 / 300) as u32;
                json!(fmt_datetime(dt.days() as i64, secs, millis))
            })
            .unwrap_or(Value::Null),
        C::Time(v) => v.map(|t| json!(fmt_time(t.increments(), t.scale()))).unwrap_or(Value::Null),
        C::Date(v) => v.map(|d| json!(fmt_date(d.days() as i64))).unwrap_or(Value::Null),
        C::DateTime2(v) => v
            .map(|dt| json!(format!("{} {}", fmt_date(dt.date().days() as i64), fmt_time(dt.time().increments(), dt.time().scale()))))
            .unwrap_or(Value::Null),
        C::DateTimeOffset(v) => v
            .map(|dt| {
                let d2 = dt.datetime2();
                let off = dt.offset() as i64;
                json!(format!(
                    "{} {} {}{:02}:{:02}",
                    fmt_date(d2.date().days() as i64),
                    fmt_time(d2.time().increments(), d2.time().scale()),
                    if off < 0 { "-" } else { "+" },
                    off.abs() / 60,
                    off.abs() % 60
                ))
            })
            .unwrap_or(Value::Null),
    }
}

type PooledClient = tiberius::Client<tokio_util::compat::Compat<tokio::net::TcpStream>>;

struct PoolEntry {
    fingerprint: String,
    client: PooledClient,
    last_used: Instant,
}

/// The warm connections, with the two eviction rules kept apart on purpose.
struct Pool {
    entries: Vec<PoolEntry>,
    idle: Arc<Mutex<PoolIdleFn>>,
}

impl Pool {
    fn new(idle: Arc<Mutex<PoolIdleFn>>) -> Self {
        Self { entries: Vec::new(), idle }
    }

    /// The window in force right now. The provider is cloned out of the lock before it is called, so a
    /// provider that reads a file never holds the pool's lock while it does.
    fn window(&self) -> Option<Duration> {
        let f = self.idle.lock().unwrap_or_else(|e| e.into_inner()).clone();
        f().map(|d| d.max(POOL_IDLE_FLOOR))
    }

    /// Age eviction, and it runs first: an entry past its window is gone whatever the capacity. With no
    /// window (never close) nothing is dropped by age, which is what 0 in the settings row means.
    fn trim(&mut self) {
        let Some(w) = self.window() else { return };
        self.entries.retain(|e| e.last_used.elapsed() < w);
    }

    fn take(&mut self, fingerprint: &str) -> Option<PooledClient> {
        let i = self.entries.iter().position(|e| e.fingerprint == fingerprint)?;
        Some(self.entries.remove(i).client)
    }

    /// Drop every connection. Called when the profile it was opened for is saved or deleted: the pool must not
    /// outlive the thing it points at, and a lingering session on a server the user just repointed is exactly
    /// that.
    fn clear(&mut self) {
        self.entries.clear();
    }

    /// Put a live connection back and enforce the cap. Because `trim` ran first, the cap only ever closes
    /// a connection that is still inside its window: capacity pressure can never kill a warm connection
    /// that age would have kept, and it is never spent on an entry that was already expired.
    fn put(&mut self, fingerprint: String, client: PooledClient) {
        self.entries.push(PoolEntry { fingerprint, client, last_used: Instant::now() });
        while self.entries.len() > POOL_CAP {
            let oldest = self.entries.iter().enumerate().min_by_key(|(_, e)| e.last_used).map(|(i, _)| i);
            match oldest {
                Some(i) => {
                    self.entries.remove(i);
                }
                None => break,
            }
        }
    }
}

const SCHEMA_SQL: &str = "SELECT s.name AS [schema], t.name AS [table], c.name AS [column], ty.name AS [type], c.is_nullable, CASE WHEN kc.column_id IS NULL THEN 0 ELSE 1 END AS [pk] \
FROM sys.tables t \
JOIN sys.schemas s ON s.schema_id = t.schema_id \
JOIN sys.columns c ON c.object_id = t.object_id \
JOIN sys.types ty ON ty.user_type_id = c.user_type_id \
LEFT JOIN (SELECT ic.object_id, ic.column_id FROM sys.indexes i JOIN sys.index_columns ic ON ic.object_id = i.object_id AND ic.index_id = i.index_id WHERE i.is_primary_key = 1) kc \
ON kc.object_id = t.object_id AND kc.column_id = c.column_id \
WHERE t.is_ms_shipped = 0 \
ORDER BY s.name, t.name, c.column_id";

async fn connect_client(cfg: &ConnCfg) -> Result<PooledClient, (String, String)> {
    use tokio_util::compat::TokioAsyncWriteCompatExt;
    let addr = (cfg.host.as_str(), cfg.port);
    let tcp = match tokio::time::timeout(CONNECT_TIMEOUT, tokio::net::TcpStream::connect(addr)).await {
        Ok(Ok(t)) => t,
        Ok(Err(e)) => return Err(("connection_failed".into(), e.to_string())),
        Err(_) => return Err(("query_timeout".into(), "TCP connect exceeded 15s".into())),
    };
    let _ = tcp.set_nodelay(true);
    match tokio::time::timeout(LOGIN_AND_QUERY_TIMEOUT, tiberius::Client::connect(tiberius_config(cfg), tcp.compat_write())).await {
        Ok(Ok(c)) => Ok(c),
        Ok(Err(e)) => Err(("connection_failed".into(), format!("login: {e}"))),
        Err(_) => Err(("query_timeout".into(), "login exceeded 15s".into())),
    }
}

/// Reference `packages/server/src/dbQueryService.ts:296`: every statement runs inside a transaction that is ALWAYS rolled
/// back, so a write effect is undone mechanically even when the keyword guard above missed it.
/// `SET TRANSACTION READ ONLY` is not valid T-SQL (the reference's own field note, 2026-10-30: it broke
/// DbSchema and DbQuery outright once the connection succeeded), so this wrapper - not an isolation
/// setting - is the mechanism. BEGIN TRY/CATCH keeps a failed statement from leaving a transaction open
/// on a pooled connection, which would poison it for every later call.
fn readonly_wrapper(sql: &str) -> String {
    format!(
        "SET XACT_ABORT ON;\nBEGIN TRY\n  BEGIN TRANSACTION;\n  {sql}\n  ROLLBACK TRANSACTION;\nEND TRY\nBEGIN CATCH\n  IF @@TRANCOUNT > 0 ROLLBACK TRANSACTION;\n  THROW;\nEND CATCH"
    )
}

/// Run one read-only query on a pooled connection. A poisoned connection (mid-stream timeout or
/// transport error while draining a truncated result) is reported with `poisoned` so the worker
/// drops it instead of reusing it.
async fn run_query(client: &mut PooledClient, sql: &str, caps: Caps) -> (Result<Value, (String, String)>, bool) {
    let t0 = Instant::now();
    let wrapped = readonly_wrapper(sql);
    match tokio::time::timeout(LOGIN_AND_QUERY_TIMEOUT, client.simple_query(&wrapped)).await {
        Ok(Ok(s)) => collect_rows(s, t0, caps).await,
        Ok(Err(e)) => (Err(("query_failed".into(), e.to_string())), true),
        Err(_) => (Err(("query_timeout".into(), "query exceeded 15s".into())), true),
    }
}

/// Parameterized query path for the domain tools (DbSearch/DbProfile/...): every Arabic literal
/// travels as a bound parameter because the driver mangles Arabic text inside the SQL body
/// (reference §34.21). DbQuery keeps `simple_query` - the model writes that SQL itself.
async fn run_pquery(client: &mut PooledClient, sql: &str, params: &[crate::db_search::PParam]) -> (Result<Value, (String, String)>, bool) {
    let t0 = Instant::now();
    let mut refs: Vec<&dyn tiberius::ToSql> = Vec::with_capacity(params.len());
    for p in params {
        match p {
            crate::db_search::PParam::Str(s) => refs.push(s as &dyn tiberius::ToSql),
            crate::db_search::PParam::Int(i) => refs.push(i as &dyn tiberius::ToSql),
        }
    }
    let wrapped = readonly_wrapper(sql);
    match tokio::time::timeout(LOGIN_AND_QUERY_TIMEOUT, client.query(&wrapped, &refs)).await {
        Ok(Ok(s)) => collect_rows(s, t0, QUERY_CAPS).await,
        Ok(Err(e)) => (Err(("query_failed".into(), e.to_string())), true),
        Err(_) => (Err(("query_timeout".into(), "query exceeded 15s".into())), true),
    }
}

/// Shared row collection for both query paths: first result set only, 200-row / 64KB caps with
/// truncation declared, and the stream always drained so a pooled connection stays usable.
async fn collect_rows(mut stream: tiberius::QueryStream<'_>, t0: Instant, caps: Caps) -> (Result<Value, (String, String)>, bool) {
    use futures_util::TryStreamExt;
    let mut columns: Vec<Value> = vec![];
    let mut rows: Vec<Value> = vec![];
    let mut chars = 0usize;
    let mut truncated = false;
    let mut done_sets = false;
    loop {
        let item = match tokio::time::timeout(LOGIN_AND_QUERY_TIMEOUT, stream.try_next()).await {
            Ok(Ok(i)) => i,
            Ok(Err(e)) => return (Err(("query_failed".into(), e.to_string())), true),
            Err(_) => return (Err(("query_timeout".into(), "query exceeded 15s".into())), true),
        };
        let Some(item) = item else { break };
        match item {
            tiberius::QueryItem::Row(row) => {
                if done_sets {
                    continue; // only the first result set is surfaced (DbQuery contract)
                }
                if columns.is_empty() {
                    columns = row.columns().iter().map(|c| json!({"name": c.name(), "type": format!("{:?}", c.column_type())})).collect();
                }
                if rows.len() >= caps.rows {
                    truncated = true;
                    continue; // keep draining so the pooled connection stays usable
                }
                let mut obj = serde_json::Map::new();
                let mut overflow = false;
                for (col, cell) in row.cells() {
                    let v = serialize_cell(cell);
                    let len = v.as_str().map(|s| s.len()).unwrap_or_else(|| v.to_string().len());
                    if chars + len > caps.chars {
                        truncated = true;
                        overflow = true;
                        break;
                    }
                    chars += len;
                    obj.insert(col.name().to_string(), v);
                }
                if overflow {
                    continue; // drain the rest
                }
                rows.push(Value::Object(obj));
            }
            tiberius::QueryItem::Metadata(_) => {
                if !rows.is_empty() {
                    done_sets = true;
                }
            }
        }
    }
    (
        Ok(json!({"columns": columns, "rows": rows, "truncated": truncated, "rowCount": rows.len(), "elapsedMs": t0.elapsed().as_millis() as u64})),
        false,
    )
}

async fn run_schema(client: &mut PooledClient) -> (Result<Value, (String, String)>, bool) {
    let t0 = Instant::now();
    let (r, poisoned) = run_query(client, SCHEMA_SQL, QUERY_CAPS).await;
    let v = match r {
        Ok(v) => v,
        Err(e) => return (Err(e), poisoned),
    };
    let mut out = String::new();
    let mut tables: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
    for row in v["rows"].as_array().cloned().unwrap_or_default() {
        let key = format!("{}.{}", row["schema"].as_str().unwrap_or(""), row["table"].as_str().unwrap_or(""));
        let ty = row["type"].as_str().unwrap_or("");
        let mut spec = format!("{} {}{}", row["column"].as_str().unwrap_or(""), ty, if row["is_nullable"] == true { "?" } else { "" });
        if row["pk"] == json!(1) {
            spec.push_str(" PK");
        }
        tables.entry(key).or_default().push(spec);
    }
    let table_count = tables.len();
    let mut truncated = false;
    for (name, cols) in &tables {
        let line = format!("{name}({})\n", cols.join(", "));
        if out.len() + line.len() > MAX_RESULT_CHARS {
            truncated = true;
            break;
        }
        out.push_str(&line);
    }
    (Ok(json!({"schema": out, "truncated": truncated, "tableCount": table_count, "elapsedMs": t0.elapsed().as_millis() as u64})), poisoned)
}

/// A credential store in a scratch directory with a fixed key: the same shape the host builds at boot.
#[cfg(test)]
fn test_creds(dir: &Path) -> Arc<CredentialService> {
    Arc::new(CredentialService::new(dir.join("credentials.json"), crate::cipher::Cipher::from_secret("test-key")))
}

#[cfg(test)]
mod read_only_tests {
    use super::assert_read_only;

    #[test]
    fn selects_pass() {
        assert!(assert_read_only("SELECT TOP 10 * FROM dbo.T").is_ok());
        assert!(assert_read_only("  with x as (select 1 as a) select * from x").is_ok());
        assert!(assert_read_only("SELECT a FROM t ORDER BY 1").is_ok());
    }

    #[test]
    fn comments_and_strings_are_stripped_first() {
        // "select -- drop" must not be refused; "update" inside a string must pass.
        assert!(assert_read_only("select 1 -- drop table t").is_ok());
        assert!(assert_read_only("select 'update' as word").is_ok());
        assert!(assert_read_only("select /* delete */ 1").is_ok());
        assert!(assert_read_only("select 'it''s' as s").is_ok());
    }

    #[test]
    fn writes_and_ddl_are_rejected() {
        for sql in [
            "insert into t values (1)",
            "UPDATE t set a = 1",
            "delete from t",
            "merge into t using s on 1=1",
            "drop table t",
            "alter table t add c int",
            "create table t (a int)",
            "truncate table t",
            "exec sp_who",
            "execute dbo.thing",
            "grant select on t to u",
            "backup database d to disk = 'x'",
            "shutdown",
            "begin tran",
            "commit",
            "rollback",
            "dbcc checkdb",
            "bulk insert t from 'x'",
            "select * from openrowset('x')",
            "select * from openquery(link, 'x')",
        ] {
            assert!(assert_read_only(sql).is_err(), "should be rejected: {sql}");
        }
    }

    #[test]
    fn sp_and_xp_are_prefix_matches() {
        assert!(assert_read_only("sp_helpdb").is_err());
        assert!(assert_read_only("xp_cmdshell 'dir'").is_err());
        // a column named "sp_count" is also a prefix match - same as the reference
        assert!(assert_read_only("select sp_count from t").is_err());
        // a bare "sp" word matches the reference's prefix regex too (\bsp[a-z0-9_]*) - rejected on purpose
        assert!(assert_read_only("select 1 as sp").is_err());
    }
}

// ---------------------------------------------------------------- 2P domain tools (o144a)
//
// Reference: packages/server/src/dbSearchService.ts. Every value that comes from the user or
// from Arabic text travels as a bound parameter; identifiers come from the sys catalogs.

use crate::db_search::PParam;

impl DbProfileService {
    /// Parameterized read-only query. Domain tools only - DbQuery keeps `simple_query` because
    /// the model writes that SQL itself.
    pub fn pquery(&self, sql: &str, params: Vec<PParam>) -> Result<Value, (String, String)> {
        if let Err(kw) = assert_read_only(sql) {
            return Err(("read_only_violation".into(), format!("2P mode is read-only - statement blocked ({kw})")));
        }
        self.pooled_req(|fingerprint, cfg, resp| DbReq::PQuery { fingerprint, cfg, sql: sql.to_string(), params, resp })
    }

    fn run_plan(&self, plan: &crate::db_search::SqlPlan) -> Result<Value, (String, String)> {
        self.pquery(&plan.sql, plan.params.clone())
    }

    /// Catalog with a short TTL. A changed profile invalidates it (save/clear clear the cache).
    pub(crate) fn domain_catalog(&self) -> Result<(Vec<crate::db_domain::DbDomainTable>, String), (String, String)> {
        {
            let g = self.domain_cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((at, tables, fingerprint)) = g.as_ref() {
                if at.elapsed() < std::time::Duration::from_secs(60) {
                    return Ok((tables.clone(), fingerprint.clone()));
                }
            }
        }
        let columns = self.query(crate::db_domain::CATALOG_COLUMNS_SQL)?;
        let counts = self.query(crate::db_domain::CATALOG_ROWS_SQL)?;
        let column_rows = columns["rows"].as_array().cloned().unwrap_or_default();
        let count_rows = counts["rows"].as_array().cloned().unwrap_or_default();
        let (tables, fingerprint) = crate::db_domain::build_catalog(&column_rows, &count_rows);
        let mut g = self.domain_cache.lock().unwrap_or_else(|e| e.into_inner());
        *g = Some((Instant::now(), tables.clone(), fingerprint.clone()));
        Ok((tables, fingerprint))
    }

    fn invalidate_domain_cache(&self) {
        *self.domain_cache.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *self.meta_cache.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// Resolve the entity table for a search/profile call: explicit type, else derived from the
    /// query text, else the top entity.
    fn resolve_entity(
        &self,
        tables: &[crate::db_domain::DbDomainTable],
        profile: &crate::db_domain::DbDomainProfile,
        entity_type: Option<&str>,
        query: &str,
    ) -> crate::db_domain::DbDomainTable {
        let resolved = entity_type
            .map(str::to_string)
            .or_else(|| crate::db_search::derive_entity_type_from_query(query).map(str::to_string));
        let target = resolved
            .and_then(|t| crate::db_domain::DB_ENTITY_TABLE_MAP.iter().find(|(k, _)| *k == t).map(|(_, v)| v.to_string()))
            .unwrap_or_else(|| profile.entity.name.clone());
        tables
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(&target))
            .cloned()
            .unwrap_or_else(|| profile.entity.clone())
    }

    /// §34.21: with no explicit type, find which of the five entity tables holds this id.
    fn detect_entity_type_by_id(&self, tables: &[crate::db_domain::DbDomainTable], entity_id: i64) -> Option<String> {
        let mut selects: Vec<String> = vec![];
        let mut types: Vec<String> = vec![];
        for (entity_type, table_name) in crate::db_domain::DB_ENTITY_TABLE_MAP {
            let Some(table) = tables.iter().find(|t| t.name.eq_ignore_ascii_case(table_name)) else { continue };
            let pk = table
                .columns
                .iter()
                .find(|c| c.is_primary_key)
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "Id".to_string());
            // The entity type is a fixed literal from our own map (never user text).
            selects.push(format!(
                "SELECT N'{entity_type}' AS entity_type, COUNT(*) AS n FROM {} WHERE {} = @P1",
                crate::db_domain::qualified_name(&table.schema, &table.name),
                crate::db_domain::quote_identifier(&pk)
            ));
            types.push(entity_type.to_string());
        }
        if selects.is_empty() {
            return None;
        }
        let sql = selects.join(" UNION ALL ");
        let Ok(result) = self.pquery(&sql, vec![PParam::Int(entity_id)]) else { return None };
        result["rows"].as_array().and_then(|rows| {
            rows.iter()
                .find(|r| r["n"].as_i64().unwrap_or(0) > 0)
                .and_then(|r| r["entity_type"].as_str().map(str::to_string))
        })
    }

    fn shape_search_rows(
        &self,
        result: &Value,
        entity: &crate::db_domain::DbDomainTable,
        profile: &crate::db_domain::DbDomainProfile,
        entity_type: Option<&str>,
    ) -> Vec<Value> {
        let dictionary = self.dictionary();
        result["rows"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter_map(|r| r.as_object())
            .map(|row| crate::db_entities::shape_search_row(row, entity, profile, &[], entity_type, dictionary.as_ref()))
            .collect()
    }

    fn search_one_type(
        &self,
        tables: &[crate::db_domain::DbDomainTable],
        profile: &crate::db_domain::DbDomainProfile,
        query: &str,
        limit: i64,
        entity_type: &str,
    ) -> Result<(i64, Vec<Value>, Vec<String>), (String, String)> {
        let entity = self.resolve_entity(tables, profile, Some(entity_type), "");
        let searchable: Vec<String> = profile
            .searchable_columns
            .iter()
            .filter(|c| entity.columns.iter().any(|ec| &ec.name == *c))
            .cloned()
            .collect();
        if searchable.is_empty() {
            return Err(("domain_not_configured".into(), format!("{} has no searchable text columns", entity.name)));
        }
        let lookups = crate::db_search::lookups_for_entity(&entity, tables, profile);
        let count = self.run_plan(&crate::db_search::build_count_sql(&entity, &searchable, query))?;
        let total = count["rows"].as_array().and_then(|r| r.first()).and_then(|r| r["total"].as_i64()).unwrap_or(0);
        let rows_plan = crate::db_search::build_search_sql(&entity, &lookups, &searchable, query, limit);
        let rows = self.run_plan(&rows_plan)?;
        let shaped = self.shape_search_rows(&rows, &entity, profile, Some(entity_type));
        Ok((total, shaped, searchable))
    }

    /// Normalized entity search. With no `entity_type` all five entity tables are searched and
    /// every row is tagged with its type (§34.22: a search confined to NewRecruits answered
    /// "no matches" for an officer who exists - a false zero).
    pub fn search_entities(&self, query: &str, limit: Option<i64>, entity_type: Option<&str>) -> Result<Value, (String, String)> {
        let started = Instant::now();
        let raw = query.trim();
        if raw.is_empty() {
            return Err(("invalid_input".into(), "search query is empty".into()));
        }
        let (tables, fingerprint) = self.domain_catalog()?;
        let profile = crate::db_domain::detect_domain(&tables, &fingerprint)
            .ok_or_else(|| ("domain_not_configured".into(), "no tables with a detectable key graph".into()))?;
        let limit = limit.unwrap_or(crate::db_search::DEFAULT_SEARCH_ROWS).clamp(1, crate::db_search::MAX_SEARCH_ROWS);
        let mut searched_columns: Vec<String> = vec![];
        let (total, mut rows) = match entity_type {
            Some(t) => {
                let (total, rows, cols) = self.search_one_type(&tables, &profile, raw, limit, t)?;
                searched_columns = cols;
                (total, rows)
            }
            None => {
                let mut total = 0i64;
                let mut rows: Vec<Value> = vec![];
                for (t, _) in crate::db_domain::DB_ENTITY_TABLE_MAP {
                    // One broken/missing entity table must not sink the whole search.
                    if let Ok((n, mut part, cols)) = self.search_one_type(&tables, &profile, raw, limit, t) {
                        total += n;
                        for c in cols {
                            if !searched_columns.contains(&c) {
                                searched_columns.push(c);
                            }
                        }
                        rows.append(&mut part);
                    }
                }
                (total, rows)
            }
        };
        rows.sort_by(|a, b| a["display"].as_str().unwrap_or("").cmp(b["display"].as_str().unwrap_or("")));
        let truncated = total as usize > rows.len();
        rows.truncate(limit as usize);
        Ok(json!({
            "total": total,
            "shown": rows.len(),
            "truncated": truncated,
            "rows": rows,
            "searchedColumns": searched_columns,
            "elapsedMs": started.elapsed().as_millis() as u64,
        }))
    }

    /// Full record: the entity row with lookup labels plus every related history table.
    pub fn read_entity_profile(&self, entity_id: i64, entity_type: Option<&str>) -> Result<Value, (String, String)> {
        let started = Instant::now();
        let (tables, fingerprint) = self.domain_catalog()?;
        let profile = crate::db_domain::detect_domain(&tables, &fingerprint)
            .ok_or_else(|| ("domain_not_configured".into(), "no tables with a detectable key graph".into()))?;
        let detected = entity_type.map(str::to_string).or_else(|| self.detect_entity_type_by_id(&tables, entity_id));
        let entity = self.resolve_entity(&tables, &profile, detected.as_deref(), "");
        let lookups = crate::db_search::lookups_for_entity(&entity, &tables, &profile);
        let plan = crate::db_search::build_profile_sql(&entity, &lookups, entity_id);
        let result = self.run_plan(&plan)?;
        let Some(record) = result["rows"].as_array().and_then(|r| r.first()).cloned() else {
            return Err(("entity_not_found".into(), format!("no {} with id {entity_id}", entity.name)));
        };
        let record_obj = record.as_object().cloned().unwrap_or_default();
        let dictionary = self.dictionary();
        let mut shaped = crate::db_entities::shape_profile_row(&record_obj, &entity, &profile, dictionary.as_ref());

        // Child tables: one query each (usually 3-6), newest first, capped with the cap declared.
        let mut children = serde_json::Map::new();
        for child in tables.iter() {
            if child.schema == entity.schema && child.name == entity.name {
                continue;
            }
            let Some(fk) = child.columns.iter().find_map(|c| {
                c.references.as_ref().filter(|r| r.schema == entity.schema && r.table == entity.name).map(|_| c.name.clone())
            }) else {
                continue;
            };
            let child_plan = crate::db_search::build_child_sql(child, &fk, entity_id, crate::db_search::MAX_CHILD_ROWS);
            match self.run_plan(&child_plan) {
                Ok(rows) => {
                    let mut shaped_rows: Vec<Value> = rows["rows"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default()
                        .into_iter()
                        .map(|row| {
                            // Child cells go through the same dictionary as the main row: enum
                            // values become Arabic labels, Custody = 0 stays null, and a missing
                            // dictionary leaves the raw value in place.
                            let mut obj = row.as_object().cloned().unwrap_or_default();
                            let child_key = crate::db_meta::table_key(&child.schema, &child.name);
                            for (k, v) in obj.iter_mut() {
                                *v = crate::db_meta::translate_cell(dictionary.as_ref(), &child_key, k, v);
                            }
                            Value::Object(obj)
                        })
                        .collect();
                    if !shaped_rows.is_empty() {
                        crate::db_entities::order_child_rows(&mut shaped_rows);
                        let capped = shaped_rows.len() as i64 >= crate::db_search::MAX_CHILD_ROWS;
                        children.insert(
                            child.name.clone(),
                            json!({"rows": shaped_rows, "truncated": capped}),
                        );
                    }
                }
                // A broken child table must not sink the whole record - it is named, not hidden.
                Err((code, message)) => {
                    children.insert(child.name.clone(), json!({"error": format!("{code}: {message}")}));
                }
            }
        }
        shaped["children"] = Value::Object(children);
        shaped["elapsedMs"] = json!(started.elapsed().as_millis() as u64);
        Ok(shaped)
    }
}

#[cfg(test)]
mod prompt_context_tests {
    use super::*;

    fn input(prompt: Option<&str>, password: &str) -> Value {
        let mut v = json!({"engine": "mssql", "host": "db.example", "port": 1433, "username": "u", "password": password, "database": "Recruits", "encrypt": true});
        if let Some(p) = prompt {
            v["systemPrompt"] = json!(p);
        }
        v
    }

    #[test]
    fn saved_custom_instructions_reach_the_prompt_context_without_the_secret() {
        let d = tempfile::tempdir().unwrap();
        let s = DbProfileService::new(d.path().to_path_buf(), test_creds(d.path()));
        assert_eq!(s.prompt_context(), None, "no profile, no context");
        s.save(&input(Some("Answer in Arabic."), "pw")).unwrap();
        let c = s.prompt_context().unwrap();
        assert_eq!((c.engine.as_str(), c.host.as_str(), c.port, c.database.as_str()), ("mssql", "db.example", 1433, "Recruits"));
        assert_eq!(c.custom_system_prompt, "Answer in Arabic.");
        assert!(!format!("{c:?}").contains("pw"));
        // a later save without systemPrompt keeps the stored instructions (existing behavior)
        s.save(&input(None, "")).unwrap();
        assert_eq!(s.prompt_context().unwrap().custom_system_prompt, "Answer in Arabic.");
        s.clear().unwrap();
        assert_eq!(s.prompt_context(), None);
    }

    #[test]
    fn profile_without_a_secret_is_not_a_usable_mode() {
        let d = tempfile::tempdir().unwrap();
        let s = DbProfileService::new(d.path().to_path_buf(), test_creds(d.path()));
        s.save(&input(Some("x"), "")).unwrap();
        assert_eq!(s.prompt_context(), None);
    }

    #[test]
    fn save_rejects_instructions_over_the_reference_limit_in_utf16_units() {
        let d = tempfile::tempdir().unwrap();
        let s = DbProfileService::new(d.path().to_path_buf(), test_creds(d.path()));
        assert!(s.save(&input(Some(&"x".repeat(20_000)), "pw")).is_ok());
        assert!(s.save(&input(Some(&"x".repeat(20_001)), "pw")).is_err());
        assert!(s.save(&input(Some(&"😀".repeat(10_000)), "pw")).is_ok());
        assert!(s.save(&input(Some(&"😀".repeat(10_001)), "pw")).is_err(), "astral chars count as 2, like zod");
        assert_eq!(s.prompt_context().unwrap().custom_system_prompt, "😀".repeat(10_000), "a rejected save changes nothing");
    }
}

#[cfg(test)]
mod tls_root_tests {
    use super::*;

    /// An encrypted connection must not need the platform trust store.
    ///
    /// The defect this pins: tiberius's default root source is the OS store (rustls-native-certs). Android has
    /// none, so the store comes back empty and tiberius fails closed with "no usable CA certificates found in
    /// the platform trust store" - every encrypted SQL Server connection on the phone, before any TLS byte.
    ///
    /// The test empties the platform store the way Android does (rustls-native-certs reads SSL_CERT_FILE and
    /// SSL_CERT_DIR; pointing both at an empty file and an empty directory is the same "no roots" state), then
    /// drives the real connect path against a peer that answers PRELOGIN and closes. Reaching the TLS handshake
    /// at all proves a root store was built; failing at the handshake is the expected, honest outcome. With
    /// `trust_webpki_roots()` removed from `tiberius_config` this fails with the platform-store message instead.
    ///
    /// The two env vars are process-wide. The only reader of the platform store in this crate is tiberius, and
    /// its other test (a refused TCP connect on port 1) expects a failed connection either way, so nothing else
    /// here can observe them.
    #[test]
    fn an_encrypted_connection_does_not_need_the_platform_trust_store() {
        use std::io::{Read, Write};

        let dir = tempfile::tempdir().unwrap();
        let empty_pem = dir.path().join("empty.pem");
        std::fs::write(&empty_pem, b"").unwrap();
        let empty_dir = dir.path().join("certs");
        std::fs::create_dir_all(&empty_dir).unwrap();

        // A peer that answers the TDS PRELOGIN with "encryption on" and then closes. The TLS handshake that
        // follows cannot succeed - what matters is that the client gets far enough to attempt one.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let peer = std::thread::spawn(move || {
            if let Ok((mut sock, _)) = listener.accept() {
                let mut head = [0u8; 8];
                if sock.read_exact(&mut head).is_ok() {
                    let len = u16::from_be_bytes([head[2], head[3]]) as usize;
                    let mut body = vec![0u8; len.saturating_sub(8)];
                    let _ = sock.read_exact(&mut body);
                    // PRELOGIN response: header(type 0x04, EOM, length, spid, packetid 1, window) + one
                    // ENCRYPTION option (token 0x01, offset 6, len 1, ENCRYPT_ON) + terminator 0xFF.
                    let payload = [0x01u8, 0x00, 0x06, 0x00, 0x01, 0xFF, 0x01];
                    let total = (8 + payload.len()) as u16;
                    let mut out = vec![0x04u8, 0x01];
                    out.extend_from_slice(&total.to_be_bytes());
                    out.extend_from_slice(&[0x00, 0x00, 0x01, 0x00]);
                    out.extend_from_slice(&payload);
                    let _ = sock.write_all(&out);
                    let _ = sock.flush();
                }
                // Drop the socket: the client's TLS handshake sees a closed peer.
            }
        });

        let cfg = ConnCfg {
            host: "127.0.0.1".into(),
            port,
            username: "sa".into(),
            password: "x".into(),
            database: "master".into(),
            encrypt: true,
        };

        let prev_file = std::env::var_os("SSL_CERT_FILE");
        let prev_dir = std::env::var_os("SSL_CERT_DIR");
        std::env::set_var("SSL_CERT_FILE", &empty_pem);
        std::env::set_var("SSL_CERT_DIR", &empty_dir);
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let outcome = rt.block_on(test_connection(cfg));
        match prev_file {
            Some(v) => std::env::set_var("SSL_CERT_FILE", v),
            None => std::env::remove_var("SSL_CERT_FILE"),
        }
        match prev_dir {
            Some(v) => std::env::set_var("SSL_CERT_DIR", v),
            None => std::env::remove_var("SSL_CERT_DIR"),
        }
        peer.join().ok();

        assert!(!outcome.ok, "a peer that closes mid-handshake cannot succeed");
        let err = outcome.error.unwrap_or_default();
        assert!(
            !err.contains("no usable CA certificates") && !err.contains("could not load platform certificates"),
            "the encrypted path must not depend on the platform trust store: {err}"
        );
    }
}

#[cfg(test)]
mod pool_tests {
    use super::*;

    /// The idle window's two edges, both reachable without a server: the floor and "never close".
    #[test]
    fn a_short_window_is_lifted_to_the_floor_and_zero_means_never_close() {
        let zero: PoolIdleFn = Arc::new(|| Some(Duration::from_secs(0)));
        let short = Pool::new(Arc::new(Mutex::new(zero)));
        assert_eq!(short.window(), Some(POOL_IDLE_FLOOR), "a window below the floor would reconnect per query");
        let never_fn: PoolIdleFn = Arc::new(|| None);
        let never = Pool::new(Arc::new(Mutex::new(never_fn)));
        assert_eq!(never.window(), None, "0 in the settings row means never close, and must not read as an empty window");
        let default_fn: PoolIdleFn = Arc::new(|| Some(POOL_IDLE_DEFAULT));
        let decided = Pool::new(Arc::new(Mutex::new(default_fn)));
        assert_eq!(decided.window(), Some(Duration::from_secs(90 * 60)));
    }

    /// PoolDown is reachable with no database server anywhere: a profile pointing at a closed port fails the
    /// connect itself, and the failure is what the tools' refusal text then names. Nothing here needs SQL Server.
    #[test]
    fn a_closed_port_is_reported_as_pool_down_without_a_server() {
        let dir = std::env::temp_dir().join(format!("reev-dbpool-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("db-profile.json"),
            json!({"version": 1, "engine": "mssql", "host": "127.0.0.1", "port": 1, "username": "u", "database": "d",
                   "encrypt": false, "applicationName": "Reev 2P Mode", "updatedAt": "2026-12-06T00:00:00Z"})
            .to_string(),
        )
        .unwrap();
        std::fs::write(dir.join("db-secret"), b"pw").unwrap();
        let svc = DbProfileService::new(dir.clone(), test_creds(&dir));
        assert_eq!(svc.pool_health(), PoolHealth::Untried, "nothing has been attempted yet");
        let out = svc.warm().expect("a profile and a secret are present, so there is something to warm");
        assert!(out.is_err(), "nothing listens on port 1, so the connect has to fail: {out:?}");
        match svc.pool_health() {
            PoolHealth::Down(why) => assert!(!why.is_empty(), "the cause has to be nameable, not an empty string"),
            other => panic!("expected PoolDown, got {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The empty-password guard: a profile whose secret is gone is refused before any socket is opened, never
    /// turned into a login attempt with an empty password. That attempt counts toward the server's lockout policy
    /// and lands in its audit log, on a machine the user does not own.
    #[test]
    fn a_profile_with_no_password_is_refused_instead_of_attempting_a_login() {
        let dir = std::env::temp_dir().join(format!("reev-dbguard-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("db-profile.json"),
            json!({"version": 1, "engine": "mssql", "host": "127.0.0.1", "port": 1, "username": "u", "database": "d",
                   "encrypt": false, "applicationName": "Reev 2P Mode", "updatedAt": "2026-12-06T00:00:00Z"})
            .to_string(),
        )
        .unwrap();
        let svc = DbProfileService::new(dir.clone(), test_creds(&dir));
        let err = match svc.resolve_conn(None) {
            Ok(_) => panic!("an empty password must be refused before any connect"),
            Err(e) => e,
        };
        match err {
            ServiceError::NotFound(m) => assert!(m.starts_with("db_secret_missing"), "the refusal has to name the missing password: {m}"),
            _ => panic!("expected the missing-password refusal"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// The password's move off the plaintext file. These are the two properties the design rests on: the plaintext
/// only disappears once the store reads the same value back, and an unreadable store is reported as unreadable
/// rather than as a password the user never saved.
#[cfg(test)]
mod secret_tests {
    use super::*;

    fn profile_json() -> String {
        json!({"version": 1, "engine": "mssql", "host": "127.0.0.1", "port": 1, "username": "u", "database": "d",
               "encrypt": false, "applicationName": "Reev 2P Mode", "updatedAt": "2026-12-06T00:00:00Z"})
        .to_string()
    }

    fn scratch(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("reev-dbsecret-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("db-profile.json"), profile_json()).unwrap();
        dir
    }

    #[test]
    fn a_plaintext_secret_is_migrated_into_the_store_and_the_file_is_removed() {
        let dir = scratch("migrate");
        std::fs::write(dir.join("db-secret"), b"pw").unwrap();
        let svc = DbProfileService::new(dir.clone(), test_creds(&dir));
        assert!(!dir.join("db-secret").exists(), "the plaintext goes only after the store reads the same value back");
        assert_eq!(svc.credentials.load(SECRET_CRED_KEY).unwrap().as_deref(), Some("pw"));
        assert!(svc.secret_ready(), "the migrated password is the one the pool uses");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_second_start_over_a_migrated_profile_is_idempotent() {
        let dir = scratch("idempotent");
        std::fs::write(dir.join("db-secret"), b"pw").unwrap();
        let _first = DbProfileService::new(dir.clone(), test_creds(&dir));
        let second = DbProfileService::new(dir.clone(), test_creds(&dir));
        assert_eq!(second.credentials.load(SECRET_CRED_KEY).unwrap().as_deref(), Some("pw"));
        assert!(second.secret_ready());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unreadable_store_is_reported_as_unreadable_not_as_missing() {
        let dir = scratch("unreadable");
        std::fs::write(dir.join("db-secret"), b"pw").unwrap();
        // Migrate under one key, then open the same files with a different key: every value stops decrypting,
        // which is what a changed app key looks like from here.
        let _migrated = DbProfileService::new(dir.clone(), test_creds(&dir));
        let other = Arc::new(CredentialService::new(
            dir.join("credentials.json"),
            crate::cipher::Cipher::from_secret("a-different-key"),
        ));
        let svc = DbProfileService::new(dir.clone(), other);
        assert!(svc.stored_secret().is_err(), "an unreadable store must be an error, never None");
        assert!(!svc.secret_ready());
        let a = svc.availability(svc.read_profile().as_ref());
        assert_eq!(a["available"], json!(false));
        assert_eq!(a["secretFault"], json!("credential_unreadable"), "the cause has to survive to the refusal text");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod cert_text_tests {
    use super::*;

    /// The classifier and the sentence are deliberately duplicated on the two
    /// surfaces. This test holds the Rust half to the tokens and to the exact
    /// wording, so a change on one side that misses the other shows up as a
    /// failure here rather than as two different stories for the same failure.
    #[test]
    fn a_certificate_failure_is_reported_as_one_sentence() {
        for raw in [
            "invalid peer certificate: UnknownIssuer",
            "no usable CA certificates found in the platform trust store",
            "tls handshake failed: self-signed certificate",
            "received fatal alert: HandshakeFailure",
        ] {
            assert!(is_certificate_failure(raw), "not classified as certificate trust: {raw}");
            assert_eq!(
                humanize_error(&format!("connection_failed: login: {raw}")),
                format!("connection_failed: {CERT_FAILURE_TEXT}"),
                "the code prefix survives, the library text does not"
            );
            assert_eq!(
                humanize_pair(("connection_failed".to_string(), format!("login: {raw}"))),
                ("connection_failed".to_string(), CERT_FAILURE_TEXT.to_string())
            );
        }

        // Everything else keeps the hub's text: it names a host, a login or an
        // object, and that detail is worth showing.
        for raw in [
            "Login failed for user sa",
            "TCP connect exceeded 15s",
            "Connection refused (os error 111)",
            "Invalid object name dbo.Orderz",
        ] {
            assert!(!is_certificate_failure(raw), "wrongly classified: {raw}");
            assert_eq!(humanize_error(&format!("connection_failed: login: {raw}")), format!("connection_failed: login: {raw}"));
            assert_eq!(humanize_pair(("connection_failed".to_string(), raw.to_string())), ("connection_failed".to_string(), raw.to_string()));
        }

        assert!(!is_certificate_failure(""));
        // No prefix at all: the sentence stands alone rather than growing a
        // stray colon.
        assert_eq!(humanize_error("no usable CA certificates found in the platform trust store"), CERT_FAILURE_TEXT);
    }

    /// The health cell is the tools' refusal text, not an internal detail: it is
    /// read back as `DbPortState::PoolDown(why)` and shown. A certificate failure
    /// has to arrive there as the same sentence the settings row shows.
    #[test]
    fn the_health_cell_carries_the_sentence_the_tools_show() {
        let raw = ("connection_failed".to_string(), "invalid peer certificate: UnknownIssuer".to_string());
        match health_down(&raw) {
            PoolHealth::Down(why) => assert_eq!(why, CERT_FAILURE_TEXT),
            other => panic!("a failed connect must record Down, got {other:?}"),
        }
        let login = ("connection_failed".to_string(), "Login failed for user sa".to_string());
        match health_down(&login) {
            PoolHealth::Down(why) => assert_eq!(why, "Login failed for user sa", "a login failure keeps its own text"),
            other => panic!("a failed connect must record Down, got {other:?}"),
        }
    }
}
