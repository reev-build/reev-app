//! Hub-facing API: JSON params in, JSON result out, one `call` entry point for the WS agent to
//! register as a channel. Names and shapes are listed in `METHODS` and docs/hub-search-api.md.
//! File names for export/import/backup are bare names inside the configured directories: no
//! separators, no leading dot. Nothing here writes the CLI db.
use crate::export::{redact_secret_lines, ExportOptions, ImportMode};
use crate::durability::Recovery;
use crate::{FeedOptions, FtsIndex, MessageHit, SearchOptions};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// Name and shape of one hub method, for discovery.
pub struct MethodSig {
    /// Method name, for example `search.messages`.
    pub name: &'static str,
    /// Parameter shape, as text.
    pub params: &'static str,
    /// Result shape, as text.
    pub result: &'static str,
}

/// All methods accepted by [`Hub::call`]. Details in docs/hub-search-api.md.
pub const METHODS: &[MethodSig] = &[
    MethodSig { name: "search.messages", params: "{query:string, sessionId?:string, projectId?:string, role?:string, since?:int, until?:int, limit?:int(1..100, default 20), offset?:int, prefixLast?:bool(default true), bestPerSession?:bool}", result: "{ranking:{mode:\"relevance\"|\"recent\",scanCap},hits:[{messageId,sessionId,sessionTitle,seq,role,ts,score,snippet,highlights:[[start,end]],explain:{inTitle,terms:[{term,count,prefix,inTitle}]}}]}  (highlights are UTF-16 offsets into snippet; explain counts are occurrences in the whole message and title, and a quoted phrase counts once per run of its words)" },
    MethodSig { name: "search.sessions", params: "{query:string, limit?:int(1..100, default 20)}", result: "{sessions:[{sessionId,title,projectId,updatedAt,score}]}" },
    MethodSig { name: "search.findInSession", params: "{sessionId:string, query:string, max?:int(1..5000, default 500)}", result: "{matches:[{messageId,seq,index,start,end}], truncated:bool}  (start/end are UTF-16 offsets into the original message text)" },
    MethodSig { name: "search.sync", params: "{prune?:bool(default true)}", result: "{source?:\"engine\",sessionsSeen,sessionsReindexed,sessionsUnchanged,sessionsPruned,messagesIndexed,messagesTruncated?,partsSkippedBadJson,sessionsSkipped?,sessionsTruncated?,truncated?}  (source engine = fed from the engine session store, no CLI db configured)" },
    MethodSig { name: "search.status", params: "{}", result: "{sessions,messages,schemaVersion,normVersion,rebuiltOnOpen,cliStoreConfigured,engineStoreConfigured,feedBehind,feedLastAt,feedLastError}" },
    MethodSig { name: "export.create", params: "{name:string, sessionIds?:string[], secrets?:\"block\"|\"redactLines\"|\"excludeMessages\"|\"allow\" (default \"block\")}", result: "{name,sessions,messages,bytes,sha256,redactedMessages,excludedMessages}; error secrets_found (details:[{sessionId,messageId?,kind,line}]) under block" },
    MethodSig { name: "export.import", params: "{name:string, mode?:\"merge\"|\"skipExisting\"(default merge)}", result: "{sessionsAdded,sessionsUpdated,sessionsSkipped,messagesUpserted}; error bad_export on any corrupt file (nothing is changed)" },
    MethodSig { name: "export.list", params: "{}", result: "{files:[{name,bytes}]}" },
    MethodSig { name: "backup.create", params: "{name?:string}", result: "{name,bytes}  (full index DB copy, stays in the backup dir, not scanned: do not share it)" },
];

/// Error returned to hub callers. `code` is one of `bad_params`, `bad_export`, `not_found`, `internal`.
#[derive(Debug, Clone, PartialEq)]
pub struct HubError {
    /// Stable machine-readable code.
    pub code: &'static str,
    /// Human-readable message.
    pub message: String,
    /// Extra structured details, if any.
    pub details: Option<Value>,
}
impl HubError {
    fn new(code: &'static str, m: impl Into<String>) -> Self {
        Self { code, message: m.into(), details: None }
    }
    /// JSON form: `{code, message, details?}`.
    pub fn to_json(&self) -> Value {
        let mut m = json!({"code": self.code, "message": self.message});
        if let Some(d) = &self.details {
            m["details"] = d.clone();
        }
        m
    }
}
impl<E: Into<crate::FtsError>> From<E> for HubError {
    fn from(e: E) -> Self {
        let e: crate::FtsError = e.into();
        match e {
            crate::FtsError::BadExport(m) => HubError::new("bad_export", m),
            crate::FtsError::Io(e) if e.kind() == std::io::ErrorKind::NotFound => HubError::new("not_found", e.to_string()),
            other => HubError::new("internal", other.to_string()),
        }
    }
}
type R<T> = Result<T, HubError>;

/// One `search.messages` hit as the hub's JSON shape, ranking evidence included. Shared with the
/// adaptive path in `reev-hub` so both answer the same shape from one place.
pub fn hit_json(h: &MessageHit) -> Value {
    json!({
        "messageId": h.message_id, "sessionId": h.session_id, "sessionTitle": h.session_title,
        "seq": h.seq, "role": h.role, "ts": h.ts, "score": h.score, "snippet": h.snippet,
        "highlights": h.highlights.iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>(),
        "explain": {
            "inTitle": h.explain.in_title,
            "terms": h.explain.terms.iter().map(|t| json!({
                "term": t.term, "count": t.count, "prefix": t.prefix, "inTitle": t.in_title })).collect::<Vec<_>>()
        }
    })
}

/// Paths and settings for a [`Hub`].
#[derive(Debug, Clone)]
pub struct HubConfig {
    /// Path of the FTS index database.
    pub fts_db: PathBuf,
    /// Path to the CLI db.sqlite (opened read-only per sync). None disables search.sync.
    pub cli_db: Option<PathBuf>,
    /// Directory for export and import files. Names are bare file names inside it.
    pub export_dir: PathBuf,
    /// Directory for index backups.
    pub backup_dir: PathBuf,
    /// Root of the engine's own session store (`<root>/<session_id>/meta.json` + `messages.jsonl`, the
    /// `reev-agent-core` `FileStore` layout). Set on device, where there is no CLI db: the read path and
    /// `search.sync` feed the index from here. None disables the engine feed.
    pub engine_sessions: Option<PathBuf>,
    /// Bounds for one engine feed pass.
    pub feed: FeedOptions,
}

/// JSON-in, JSON-out facade over the index, sync, export and backup. Single-threaded; wrap in [`SharedHub`] to share.
pub struct Hub {
    ix: FtsIndex,
    cfg: HubConfig,
    last_feed: Option<std::time::Instant>,
}

/// Least time between two read-path feed passes: a burst of searches costs one store scan.
const FEED_MIN_GAP: std::time::Duration = std::time::Duration::from_millis(1500);

fn p_str(p: &Value, k: &str) -> R<Option<String>> {
    match p.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        _ => Err(HubError::new("bad_params", format!("{k} must be a string"))),
    }
}
fn p_req(p: &Value, k: &str) -> R<String> {
    p_str(p, k)?.ok_or_else(|| HubError::new("bad_params", format!("{k} is required")))
}
fn p_int(p: &Value, k: &str) -> R<Option<i64>> {
    match p.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_i64().map(Some).ok_or_else(|| HubError::new("bad_params", format!("{k} must be an integer"))),
    }
}
fn p_bool(p: &Value, k: &str) -> R<Option<bool>> {
    match p.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        _ => Err(HubError::new("bad_params", format!("{k} must be a boolean"))),
    }
}
fn clamp(v: Option<i64>, lo: i64, hi: i64, d: i64) -> usize {
    v.unwrap_or(d).clamp(lo, hi) as usize
}
fn safe_name(n: &str) -> R<()> {
    let ok = !n.is_empty() && n.len() <= 80 && !n.starts_with('.') && n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if ok { Ok(()) } else { Err(HubError::new("bad_params", "name must be 1-80 chars of letters, digits, '.', '_' or '-', not starting with '.'")) }
}
fn with_ext(n: &str, ext: &str) -> String {
    if n.ends_with(ext) { n.to_string() } else { format!("{n}{ext}") }
}

impl Hub {
    /// Open the index at `cfg.fts_db` and keep `cfg`.
    pub fn open(cfg: HubConfig) -> R<Self> {
        let ix = FtsIndex::open(&cfg.fts_db)?;
        Ok(Self { ix, cfg, last_feed: None })
    }

    /// Boot-time open: a torn index is restored from the newest verified backup, or recreated empty, instead of
    /// failing the whole search channel for the life of the process. The returned [`Recovery`] says what was
    /// done; when `needs_resync` is true the index is derived data that must be refilled before its answers
    /// can be trusted, and a caller that skips that is serving an empty index as if it were the truth.
    pub fn open_recovering(cfg: HubConfig) -> R<(Self, Recovery)> {
        let (ix, rec) = FtsIndex::open_recovering(&cfg.fts_db)?;
        Ok((Self { ix, cfg, last_feed: None }, rec))
    }
    /// The underlying index, read-only.
    pub fn index(&self) -> &FtsIndex {
        &self.ix
    }

    /// Bring the index up to date from the engine session store, at most once per [`FEED_MIN_GAP`].
    /// Called before reads so a session written a moment ago is searchable without waiting for a hook.
    /// Off when a CLI db is configured (that store is synced on demand, exactly as before) and never
    /// fatal: a feed error is recorded in the index and reported by `search.status`, not raised here.
    pub fn refresh_feed(&mut self) {
        if self.cfg.cli_db.is_some() {
            return;
        }
        let Some(root) = self.cfg.engine_sessions.clone() else { return };
        if self.last_feed.is_some_and(|t| t.elapsed() < FEED_MIN_GAP) {
            return;
        }
        self.last_feed = Some(std::time::Instant::now());
        let _ = self.ix.feed_from_store(&root, &self.cfg.feed, true);
    }

    /// Call `method` with JSON `params` (an object or null) using the current time.
    pub fn call(&mut self, method: &str, params: &Value) -> R<Value> {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        self.call_at(method, params, now)
    }

    /// Like [`Hub::call`] with an explicit unix time `now` (seconds), for tests.
    pub fn call_at(&mut self, method: &str, p: &Value, now: i64) -> R<Value> {
        let empty = Value::Object(Map::new());
        let p = if p.is_null() { &empty } else { p };
        if !p.is_object() {
            return Err(HubError::new("bad_params", "params must be an object"));
        }
        if matches!(method, "search.messages" | "search.sessions" | "search.findInSession" | "search.status") {
            self.refresh_feed();
        }
        match method {
            "search.messages" => {
                let o = SearchOptions {
                    session_id: p_str(p, "sessionId")?,
                    project: p_str(p, "projectId")?,
                    role: p_str(p, "role")?,
                    since: p_int(p, "since")?,
                    until: p_int(p, "until")?,
                    limit: clamp(p_int(p, "limit")?, 1, 100, 20),
                    offset: clamp(p_int(p, "offset")?, 0, 100_000, 0),
                    prefix_last: p_bool(p, "prefixLast")?.unwrap_or(true),
                    best_per_session: p_bool(p, "bestPerSession")?.unwrap_or(false),
                    rank: match p_str(p, "rank")?.as_deref() {
                        None | Some("relevance") => crate::Rank::Relevance,
                        Some("recent") => crate::Rank::Recent,
                        Some(_) => return Err(HubError::new("bad_params", "rank must be \"relevance\" or \"recent\"")),
                    },
                    scan_cap: p_int(p, "scanCap")?.map(|n| clamp(Some(n), 1, 10_000_000, 100_000)),
                };
                let hits = self.ix.search(&p_req(p, "query")?, &o)?;
                let mode = if o.rank == crate::Rank::Recent { "recent" } else { "relevance" };
                Ok(json!({"ranking": {"mode": mode, "scanCap": o.scan_cap}, "hits": hits.iter().map(hit_json).collect::<Vec<_>>()}))
            }
            "search.sessions" => {
                let hits = self.ix.search_sessions(&p_req(p, "query")?, clamp(p_int(p, "limit")?, 1, 100, 20))?;
                Ok(json!({"sessions": hits.iter().map(|h| json!({
                    "sessionId": h.session_id, "title": h.title, "projectId": h.project, "updatedAt": h.updated_at, "score": h.score })).collect::<Vec<_>>()}))
            }
            "search.findInSession" => {
                let max = clamp(p_int(p, "max")?, 1, 5000, 500);
                let m = self.ix.find_in_session(&p_req(p, "sessionId")?, &p_req(p, "query")?, max + 1)?;
                let truncated = m.len() > max;
                Ok(json!({"truncated": truncated, "matches": m.iter().take(max).map(|x| json!({
                    "messageId": x.message_id, "seq": x.seq, "index": x.index, "start": x.start, "end": x.end })).collect::<Vec<_>>()}))
            }
            "search.sync" => {
                let prune = p_bool(p, "prune")?.unwrap_or(true);
                // On device there is no CLI store: the engine's own session files are the source. The CLI
                // path below is untouched when one is configured.
                if self.cfg.cli_db.is_none() {
                    if let Some(root) = self.cfg.engine_sessions.clone() {
                        let r = self.ix.feed_from_store(&root, &self.cfg.feed, prune)?;
                        self.last_feed = Some(std::time::Instant::now());
                        return Ok(json!({"source": "engine", "sessionsSeen": r.sessions_seen, "sessionsReindexed": r.sessions_indexed,
                                  "sessionsUnchanged": r.sessions_unchanged, "sessionsPruned": r.sessions_pruned,
                                  "messagesIndexed": r.messages_indexed, "messagesTruncated": r.messages_truncated, "partsSkippedBadJson": r.messages_skipped_bad_json,
                                  "sessionsSkipped": r.sessions_skipped, "sessionsTruncated": r.sessions_truncated, "truncated": r.truncated}));
                    }
                }
                let Some(cli) = &self.cfg.cli_db else { return Err(HubError::new("no_cli_store", "no CLI store configured")) };
                let conn = reev_data::db::open_cli_store_read_only(cli).map_err(|e| HubError::new("cli_store", e.to_string()))?;
                let r = self.ix.sync_from_cli(&conn, prune)?;
                Ok(json!({"sessionsSeen": r.sessions_seen, "sessionsReindexed": r.sessions_reindexed, "sessionsUnchanged": r.sessions_unchanged,
                          "sessionsPruned": r.sessions_pruned, "messagesIndexed": r.messages_indexed, "partsSkippedBadJson": r.parts_skipped_bad_json}))
            }
            "search.status" => {
                let feed = self.ix.feed_state()?;
                Ok(json!({
                    "sessions": self.ix.session_count()?, "messages": self.ix.message_count()?,
                    "schemaVersion": crate::SCHEMA_VERSION, "normVersion": crate::NORM_VERSION,
                    "rebuiltOnOpen": self.ix.rebuilt_on_open(), "cliStoreConfigured": self.cfg.cli_db.is_some(),
                    "engineStoreConfigured": self.cfg.engine_sessions.is_some(),
                    "feedBehind": feed.behind, "feedLastAt": feed.last_at, "feedLastError": feed.last_error }))
            }
            "export.create" => self.export_create(p, now),
            "export.import" => {
                let name = with_ext(&p_req(p, "name")?, ".reevx");
                safe_name(&name)?;
                let mode = match p_str(p, "mode")?.as_deref() {
                    None | Some("merge") => ImportMode::Merge,
                    Some("skipExisting") => ImportMode::SkipExistingSessions,
                    Some(_) => return Err(HubError::new("bad_params", "mode must be merge or skipExisting")),
                };
                let r = self.ix.import_from(&self.cfg.export_dir.join(&name), mode)?;
                Ok(json!({"sessionsAdded": r.sessions_added, "sessionsUpdated": r.sessions_updated, "sessionsSkipped": r.sessions_skipped, "messagesUpserted": r.messages_upserted}))
            }
            "export.list" => {
                let mut files = Vec::new();
                if let Ok(rd) = std::fs::read_dir(&self.cfg.export_dir) {
                    for e in rd.flatten() {
                        let n = e.file_name().to_string_lossy().to_string();
                        if n.ends_with(".reevx") {
                            files.push(json!({"name": n, "bytes": e.metadata().map(|m| m.len()).unwrap_or(0)}));
                        }
                    }
                }
                files.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
                Ok(json!({"files": files}))
            }
            "backup.create" => {
                let name = match p_str(p, "name")? {
                    Some(n) => with_ext(&n, ".sqlite"),
                    None => format!("fts-{now}.sqlite"),
                };
                safe_name(&name)?;
                let dest = self.cfg.backup_dir.join(&name);
                self.ix.backup_database(&dest)?;
                Ok(json!({"name": name, "bytes": std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0)}))
            }
            other => Err(HubError::new("unknown_method", format!("unknown method {other}"))),
        }
    }

    fn export_create(&mut self, p: &Value, now: i64) -> R<Value> {
        let name = with_ext(&p_req(p, "name")?, ".reevx");
        safe_name(&name)?;
        let ids: Option<Vec<String>> = match p.get("sessionIds") {
            None | Some(Value::Null) => None,
            Some(Value::Array(a)) => Some(a.iter().map(|v| v.as_str().map(String::from).ok_or_else(|| HubError::new("bad_params", "sessionIds must be strings"))).collect::<R<_>>()?),
            _ => return Err(HubError::new("bad_params", "sessionIds must be an array")),
        };
        let policy = p_str(p, "secrets")?.unwrap_or_else(|| "block".into());
        let redacted = Arc::new(AtomicU64::new(0));
        let excluded = Arc::new(AtomicU64::new(0));
        let mut o = ExportOptions { session_ids: ids.clone(), created_at: now, ..Default::default() };
        match policy.as_str() {
            "allow" => {}
            "block" => {
                let hits = self.ix.scan_secrets(ids.as_deref())?;
                if !hits.is_empty() {
                    let mut e = HubError::new("secrets_found", format!("{} possible secret(s) found; nothing was exported", hits.len()));
                    e.details = Some(Value::Array(hits.iter().take(50).map(|h| json!({"sessionId": h.session_id, "messageId": h.message_id, "kind": h.kind, "line": h.line})).collect()));
                    return Err(e);
                }
            }
            "redactLines" | "excludeMessages" => {
                let (r, x, exclude) = (redacted.clone(), excluded.clone(), policy == "excludeMessages");
                o.transform = Some(Arc::new(move |m| {
                    if exclude {
                        if !reev_snapshots::secrets::scan_text(&m.text).is_empty() {
                            x.fetch_add(1, Ordering::Relaxed);
                            return None;
                        }
                        return Some(m.clone());
                    }
                    match redact_secret_lines(&m.text) {
                        Some(t) => {
                            r.fetch_add(1, Ordering::Relaxed);
                            Some(crate::MessageRec { text: t, ..m.clone() })
                        }
                        None => Some(m.clone()),
                    }
                }));
                o.title_transform = Some(Arc::new(|t| {
                    if reev_snapshots::secrets::scan_text(t).is_empty() { t.to_string() } else { "[title removed: possible secret]".into() }
                }));
            }
            _ => return Err(HubError::new("bad_params", "secrets must be block, redactLines, excludeMessages or allow")),
        }
        std::fs::create_dir_all(&self.cfg.export_dir).map_err(crate::FtsError::from)?;
        let r = self.ix.export_to(&self.cfg.export_dir.join(&name), &o)?;
        Ok(json!({"name": name, "sessions": r.sessions, "messages": r.messages, "bytes": r.bytes, "sha256": r.sha256,
                  "redactedMessages": redacted.load(Ordering::Relaxed), "excludedMessages": excluded.load(Ordering::Relaxed)}))
    }
}

/// Cloneable, thread-safe handle: one `Hub` behind a mutex. Calls are serialized, so a search waits for a
/// running sync or export. A panic inside a call poisons nothing: the lock is recovered.
#[derive(Clone)]
pub struct SharedHub {
    inner: Arc<std::sync::Mutex<Hub>>,
}

impl SharedHub {
    /// Share an existing hub behind a mutex.
    pub fn new(hub: Hub) -> Self {
        Self { inner: Arc::new(std::sync::Mutex::new(hub)) }
    }
    /// Open a hub and share it.
    pub fn open(cfg: HubConfig) -> R<Self> {
        Ok(Self::new(Hub::open(cfg)?))
    }
    /// Blocking call (use from a worker thread).
    pub fn call(&self, method: &str, params: &Value) -> R<Value> {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.call(method, params)
    }
    /// Never blocks the async runtime: the call runs on tokio's blocking pool.
    #[cfg(feature = "async")]
    pub async fn call_async(&self, method: impl Into<String>, params: Value) -> R<Value> {
        let me = self.clone();
        let method = method.into();
        match tokio::task::spawn_blocking(move || me.call(&method, &params)).await {
            Ok(r) => r,
            Err(e) => Err(HubError::new("internal", format!("worker failed: {e}"))),
        }
    }
}
