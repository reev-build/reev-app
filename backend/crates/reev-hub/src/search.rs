//! `search`, `export` and `backup` channels over `reev_fts::hub::Hub` (docs/hub-search-api.md).
//! One Hub per process, owned by a worker thread; every call goes through it so SQLite work never
//! runs on the WS runtime. Errors keep the Hub's `{code,message,details?}` (code in the error code,
//! the JSON in the message). `search.sync` after session writes is debounced.
use reev_fts::hub::{Hub, HubConfig, METHODS};
use reev_protocol::services::{Service, SvcResult};
use serde_json::{json, Value};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Job = (String, Value, Sender<Result<Value, Value>>);

#[derive(Clone)]
pub struct SearchWorker {
    tx: Arc<Mutex<Sender<Job>>>,
    last_sync: Arc<Mutex<Option<Instant>>>,
}

impl SearchWorker {
    pub fn start(cfg: HubConfig) -> Result<Self, Value> {
        // On device the index starts empty and nothing else fills it: one bounded pass over the engine
        // session store before the first query, so the first search is not blank. Never on the CLI path
        // (that store is synced on demand) and never fatal: a feed error is recorded and reported by
        // `search.status`, and the worker starts anyway.
        let prime = cfg.cli_db.is_none() && cfg.engine_sessions.is_some();
        let (tx, rx) = channel::<Job>();
        let (ready_tx, ready_rx) = channel::<Result<(), Value>>();
        std::thread::Builder::new()
            .name("reev-search".into())
            .spawn(move || {
                // `start` returns only once the index is usable: opened, and filled if it had to be.
                // One writer: this worker owns every write to the index. The app's history-context provider opens
                // the same file with the same recovering open, but it only issues SELECTs
                // (`build_history_context`), so whichever of the two opens first repairs a torn file and the other
                // then sees a healthy one - the recovery decision is made in one place, `open_recovering`.
                let (mut hub, recovery) = match Hub::open_recovering(cfg.clone()) {
                    Ok(h) => h,
                    Err(e) => {
                        eprintln!("REEV_SEARCH_RECOVERY store=fts note=boot open failed: {}", e.message);
                        let _ = ready_tx.send(Err(e.to_json()));
                        return;
                    }
                };
                // The index is derived data. A damaged file is restored from backup or recreated at open, and
                // that must be followed by a full pass now: waiting for the next process start leaves the user
                // searching an empty index that answers as if they had never written anything. `prime` covers
                // the device case where the index simply starts empty.
                if needs_initial_sync(prime, hub.index().rebuilt_on_open(), recovery.needs_resync()) {
                    if recovery.needs_resync() {
                        eprintln!("REEV_SEARCH_RECOVERY store=fts action={} note=index refilled from the session store", recovery_name(&recovery));
                    }
                    match hub.call("search.sync", &json!({})) {
                        Ok(_) => {}
                        // The open's integrity check is skipped for a file that was clean at the last shutdown
                        // (once per FULL_CHECK_INTERVAL_SECS), so damage can surface here instead. Recover on the
                        // spot: a channel that answers every query with "database disk image is malformed" for the
                        // life of the process is the failure this boot path exists to prevent.
                        Err(e) if looks_damaged(&e.message) => {
                            eprintln!("REEV_SEARCH_RECOVERY store=fts note=index damaged during the initial sync: {}", e.message);
                            match Hub::open_recovering(cfg.clone()) {
                                Ok((h, rec)) => {
                                    hub = h;
                                    eprintln!("REEV_SEARCH_RECOVERY store=fts action={} note=index refilled after damage found at sync", recovery_name(&rec));
                                    if let Err(e) = hub.call("search.sync", &json!({})) {
                                        eprintln!("REEV_SEARCH_RECOVERY store=fts note=refill after recovery failed: {}", e.message);
                                    }
                                }
                                Err(e) => {
                                    eprintln!("REEV_SEARCH_RECOVERY store=fts note=recovery after damage failed: {}", e.message);
                                    let _ = ready_tx.send(Err(e.to_json()));
                                    return;
                                }
                            }
                        }
                        // Never report a rebuilt index that was not rebuilt: the failure stays visible in the
                        // log and in `search.status.feedLastError`, and queries answer from what is there.
                        Err(e) => eprintln!("REEV_SEARCH_RECOVERY store=fts note=initial sync failed: {}", e.message),
                    }
                }
                let _ = ready_tx.send(Ok(()));
                while let Ok((m, p, reply)) = rx.recv() {
                    let out = if m == "search.messages" { messages_adaptive(&mut hub, &p) } else { hub.call(&m, &p).map_err(|e| e.to_json()) };
                    let _ = reply.send(out);
                }
            })
            .map_err(|e| json!({"code": "internal", "message": e.to_string()}))?;
        ready_rx.recv().map_err(|_| json!({"code": "internal", "message": "search worker died"}))??;
        Ok(Self { tx: Arc::new(Mutex::new(tx)), last_sync: Arc::default() })
    }

    pub fn call(&self, method: &str, params: Value) -> Result<Value, Value> {
        let (rtx, rrx) = channel();
        self.tx
            .lock()
            .unwrap()
            .send((method.to_string(), params, rtx))
            .map_err(|_| json!({"code": "internal", "message": "search worker stopped"}))?;
        rrx.recv().map_err(|_| json!({"code": "internal", "message": "search worker stopped"}))?
    }

    /// Call after session writes: runs `search.sync` on the worker at most once per `min_gap`.
    pub fn request_sync(&self, min_gap: Duration) -> bool {
        {
            let mut l = crate::lock_recover(&self.last_sync);
            if l.is_some_and(|t| t.elapsed() < min_gap) {
                return false;
            }
            *l = Some(Instant::now());
        }
        let w = self.clone();
        std::thread::spawn(move || {
            let _ = w.call("search.sync", json!({}));
        });
        true
    }
}

/// Matches above this many messages are served newest-first instead of ranked (UI: "showing recent matches").
pub const ADAPTIVE_CAP: usize = 20_000;

fn bad(m: &str) -> Value {
    json!({"code": "bad_params", "message": m})
}

/// `search.messages` via `FtsIndex::search_adaptive(cap 20000)`: exact relevance when the query matches
/// at most the cap, otherwise the newest matches, with `degraded: true`. A caller that sets `rank` or
/// `scanCap` itself gets the Hub's own behavior (`degraded: false`).
fn messages_adaptive(hub: &mut Hub, p: &Value) -> Result<Value, Value> {
    // A session written a moment ago is searchable: the feed is incremental, so this costs a store scan.
    hub.refresh_feed();
    if p.get("rank").is_some() || p.get("scanCap").is_some() {
        let mut r = hub.call("search.messages", p).map_err(|e| e.to_json())?;
        r["degraded"] = json!(false);
        return Ok(r);
    }
    let get_s = |k: &str| match p.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        _ => Err(bad(&format!("{k} must be a string"))),
    };
    let get_i = |k: &str| match p.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_i64().map(Some).ok_or_else(|| bad(&format!("{k} must be an integer"))),
    };
    let get_b = |k: &str| match p.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        _ => Err(bad(&format!("{k} must be a boolean"))),
    };
    if !p.is_object() {
        return Err(bad("params must be an object"));
    }
    let query = get_s("query")?.ok_or_else(|| bad("query is required"))?;
    let o = reev_fts::SearchOptions {
        session_id: get_s("sessionId")?,
        project: get_s("projectId")?,
        role: get_s("role")?,
        since: get_i("since")?,
        until: get_i("until")?,
        limit: get_i("limit")?.unwrap_or(20).clamp(1, 100) as usize,
        offset: get_i("offset")?.unwrap_or(0).clamp(0, 100_000) as usize,
        prefix_last: get_b("prefixLast")?.unwrap_or(true),
        best_per_session: get_b("bestPerSession")?.unwrap_or(false),
        rank: reev_fts::Rank::Relevance,
        scan_cap: None,
    };
    let (hits, degraded) = hub
        .index()
        .search_adaptive(&query, &o, ADAPTIVE_CAP)
        .map_err(|e| json!({"code": "internal", "message": e.to_string()}))?;
    Ok(json!({"degraded": degraded, "ranking": {"mode": if degraded { "recent" } else { "relevance" }},
              "hits": hits.iter().map(reev_fts::hub::hit_json).collect::<Vec<_>>()}))
}

pub struct SearchChannel {
    worker: SearchWorker,
    channel: &'static str,
    commands: &'static [&'static str],
}

impl Service for SearchChannel {
    fn channel(&self) -> &'static str {
        self.channel
    }
    fn commands(&self) -> &'static [&'static str] {
        self.commands
    }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        let method = format!("{}.{}", self.channel, c);
        if !METHODS.iter().any(|m| m.name == method) {
            return Err(("fault.service.unknownCommand".into(), method));
        }
        self.worker.call(&method, p).map_err(|e| {
            let code = e.get("code").and_then(Value::as_str).unwrap_or("internal");
            (format!("search.{code}"), e.to_string())
        })
    }
}

/// Register `search`, `export` and `backup`. Returns the worker for debounced `request_sync`.
pub fn register_search(r: &mut reev_protocol::services::ServiceRegistry, cfg: HubConfig) -> Result<SearchWorker, Value> {
    let worker = SearchWorker::start(cfg)?;
    r.register(Arc::new(SearchChannel { worker: worker.clone(), channel: "search", commands: &["messages", "sessions", "findInSession", "sync", "status"] }));
    r.register(Arc::new(SearchChannel { worker: worker.clone(), channel: "export", commands: &["create", "import", "list"] }));
    r.register(Arc::new(SearchChannel { worker: worker.clone(), channel: "backup", commands: &["create"] }));
    Ok(worker)
}

/// Where the search index and its export/backup files live. Dirs are created on demand.
#[derive(Clone, Debug)]
pub struct SearchPaths {
    pub fts_db: std::path::PathBuf,
    /// CLI db.sqlite for `search.sync` (read-only); None disables sync.
    pub cli_db: Option<std::path::PathBuf>,
    pub export_dir: std::path::PathBuf,
    pub backup_dir: std::path::PathBuf,
    /// Root of the engine's own session store (`<root>/<session_id>/meta.json` + `messages.jsonl`).
    /// Set on device, where there is no CLI db: the index is fed from here.
    pub engine_sessions: Option<std::path::PathBuf>,
}

impl SearchPaths {
    pub fn into_config(self) -> HubConfig {
        let _ = std::fs::create_dir_all(&self.export_dir);
        let _ = std::fs::create_dir_all(&self.backup_dir);
        if let Some(p) = self.fts_db.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        HubConfig {
            fts_db: self.fts_db,
            cli_db: self.cli_db,
            export_dir: self.export_dir,
            backup_dir: self.backup_dir,
            engine_sessions: self.engine_sessions,
            feed: reev_fts::FeedOptions::default(),
        }
    }
}

/// SQLite's words for a file it cannot use. Matched here because the damage can appear after the open, at the
/// first real read or write, and the open's own check is periodic.
fn looks_damaged(message: &str) -> bool {
    let m = message.to_ascii_lowercase();
    m.contains("malformed") || m.contains("not a database") || m.contains("disk image") || m.contains("corrupt")
}

/// Name of what a recovering open did, for the device log.
fn recovery_name(rec: &reev_fts::durability::Recovery) -> &'static str {
    match rec.action {
        reev_fts::durability::RecoveryAction::None => "none",
        reev_fts::durability::RecoveryAction::RestoredBackup(_) => "restoredBackup",
        reev_fts::durability::RecoveryAction::Recreated => "recreated",
    }
}

/// Whether the index must be filled before it answers: it starts empty on device (`prime`), its schema was
/// rebuilt at open, or the open had to restore or recreate it. Each of those means the file on disk is not the
/// user's history yet, and answering from it would say they have written nothing.
fn needs_initial_sync(prime: bool, rebuilt_on_open: bool, recovery_acted: bool) -> bool {
    prime || rebuilt_on_open || recovery_acted
}

#[cfg(test)]
mod tests {
    use super::needs_initial_sync;

    #[test]
    fn an_empty_or_repaired_index_is_refilled_before_it_answers() {
        assert!(needs_initial_sync(true, false, false), "device start on an empty index");
        assert!(needs_initial_sync(false, true, false), "schema rebuilt at open");
        assert!(needs_initial_sync(false, false, true), "restored from backup, or recreated");
        assert!(!needs_initial_sync(false, false, false), "a healthy index is not refilled at every start");
    }
}

static GLOBAL: std::sync::OnceLock<SearchWorker> = std::sync::OnceLock::new();

pub fn set_global(w: SearchWorker) {
    let _ = GLOBAL.set(w);
}

/// Hook for `HubConfig::on_session_write`: debounced (30 s) `search.sync`; no-op when search is off.
pub fn sync_hook() -> Arc<dyn Fn() + Send + Sync> {
    Arc::new(|| {
        if let Some(w) = GLOBAL.get() {
            w.request_sync(Duration::from_secs(30));
        }
    })
}
