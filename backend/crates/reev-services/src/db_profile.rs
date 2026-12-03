//! `db-profile` channel: remote database profile for 2P mode (reference: packages/server/src/
//! dbProfileStore.ts + http.ts GET/PUT /api/v1/db-profile, POST /api/v1/db-profile/test).
//!
//! Contract:
//! - Public connection fields live in `<base>/.zcode/v2/db-profile.json`; the password NEVER
//!   appears there or in any view. It is stored separately in `db-secret` (0600, hub-only).
//! - save: a blank/absent password keeps the stored secret; the query pool invalidates on every
//!   save/clear (the worker drops its client; the next query reconnects).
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
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::error::{ServiceError, ServiceResult};
use crate::fsutil::atomic_write;

const MAX_SYSTEM_PROMPT: usize = 20_000;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const LOGIN_AND_QUERY_TIMEOUT: Duration = Duration::from_secs(15);
/// Outer watchdog on the RPC thread: inner timeouts (15+15) must fire first.
const WATCHDOG: Duration = Duration::from_secs(40);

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
}

struct TestOutcome {
    ok: bool,
    latency_ms: Option<u64>,
    server_version: Option<String>,
    error: Option<String>,
}

fn worker_loop(rx: Receiver<DbReq>) {
    let rt = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(rt) => rt,
        Err(e) => {
            log::error!("REEV_DB worker runtime failed: {e}");
            return;
        }
    };
    for req in rx {
        match req {
            DbReq::Test { cfg, resp } => {
                let out = rt.block_on(test_connection(cfg));
                let _ = resp.send(out);
            }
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
        // Validated TLS (static webpki roots - Android has no openssl probe paths).
        c.encryption(tiberius::EncryptionLevel::Required);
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

pub struct DbProfileService {
    root: PathBuf,
    worker: Mutex<Option<std::sync::mpsc::Sender<DbReq>>>,
}

impl DbProfileService {
    pub fn new(root: PathBuf) -> Self {
        DbProfileService { root, worker: Mutex::new(None) }
    }

    fn worker_tx(&self) -> std::sync::mpsc::Sender<DbReq> {
        let mut g = self.worker.lock().unwrap_or_else(|e| e.into_inner());
        g.get_or_insert_with(|| {
            let (tx, rx) = std::sync::mpsc::channel::<DbReq>();
            std::thread::Builder::new()
                .name("db-profile-worker".into())
                .spawn(move || worker_loop(rx))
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

    fn secret_ready(&self) -> bool {
        std::fs::metadata(secret_file(&self.root)).map(|m| m.len() > 0).unwrap_or(false)
    }

    fn availability(&self, profile: Option<&Value>) -> Value {
        let profile_file = profile.is_some();
        let secret_ready = self.secret_ready();
        json!({
            "profileFile": profile_file,
            "secretReady": secret_ready,
            "available": profile_file && secret_ready,
            // Reference: the section is visible only inside the APK (local server on Android).
            "visible": cfg!(target_os = "android"),
        })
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
            if p.chars().count() > MAX_SYSTEM_PROMPT {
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
        // The password is written (private) only when entered; absence keeps the current secret.
        if !password.is_empty() {
            atomic_write(&secret_file(&self.root), password.as_bytes(), true)?;
        }
        if let Some(p) = system_prompt {
            atomic_write(&system_prompt_file(&self.root), p.as_bytes(), true)?;
        }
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
        let password = ov
            .and_then(|m| m.get("password"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(String::from)
            .or_else(|| std::fs::read_to_string(secret_file(&self.root)).ok())
            .unwrap_or_default();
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
}
