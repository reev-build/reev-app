//! Real v4 server handlers on top of [`crate::publisher`]: `subscribe`, `resync`, `unsubscribe`,
//! `rowsRange`, `command`, `commands/query`, flush timers, snapshot + delta + recovery frames.
//!
//! Wire shapes follow the original TS schemas (`packages/shared/src/zcode-protocol-v4/transport.ts`
//! and `command.ts`):
//!   subscribe   `{topic, base?:{logEpoch,seq}, initialTailRows?, ...}`  -> `{ack:{subscriptionId,mode,logEpoch}}`
//!   resync      `{subscriptionId, base:{logEpoch,seq}|null, forceSnapshot?}` -> `{ack}`
//!   unsubscribe `{topic, subscriptionId}` -> `{}`
//!   rowsRange   `{sessionId, beforeRowId?, limit 1..=200}` -> `{rows, atSeq, atRevision, atLogEpoch, hasMore}`
//!   command     the `CommandEnvelope` itself -> `CommandAck` (final state; rejected/stale/duplicate are acks, not RPC errors)
//! Frames follow the ACK response, never precede it (original "post-response outbox").
//! Params are strict: unknown keys are `proto.invalidPayload`. Connection identity, client mode
//! and capability bits are server-injected (see `handshake::TRUSTED_ONLY_KEYS`).
//!
//! `HubConfig::legacy_client_shapes` additionally accepts and emits the shapes the first Dart
//! client invented (flat subscribe result, `{ok,mode}` resync result, `{envelope}` command
//! wrapper, `topic`/`before` rowsRange params, `forceSnapshot` on subscribe) so the existing Dart
//! e2e suite keeps running until the client is aligned. Strict mode is the product default.
use crate::codec::{default_measure, encode_topic_wire_frames, EncodeOptions};
use crate::frame::Delta;
use crate::handshake::{ClientMode, ConnectionScope};
use crate::publisher::{
    now_ms, Base, CommandExecutor, CommandInbox, ConversationPublisher, Decision, DefaultExecutor,
    ExecResult, Profile, PublishError, PublisherOptions, Reservation, SessionSeed,
};
use crate::rpc::{self, method, Message};
use crate::ws::{check_upgrade_dev, dispatch, Handler, ServerConfig, Tier};
use futures_util::{SinkExt, StreamExt};
use reev_index::{AutoResolution, PendingFact, PendingKind};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::net::TcpListener;
use std::sync::atomic::Ordering;
use tokio::sync::mpsc::unbounded_channel;
use tokio_tungstenite::tungstenite::Message as Ws;

/// Supplies the initial projection of a session (the original cold-resume/hydration hook).
pub trait SessionProvider: Send + Sync {
    fn load(&self, session_id: &str) -> Option<SessionSeed>;
}
impl<F: Fn(&str) -> Option<SessionSeed> + Send + Sync> SessionProvider for F {
    fn load(&self, session_id: &str) -> Option<SessionSeed> {
        self(session_id)
    }
}

/// Cold source for the sessions-index topic: stored session summaries of one workspace.
/// `None` = unknown workspace (the subscribe is refused with `fault.subscribe.resumeFailed`).
pub trait IndexProvider: Send + Sync {
    fn summaries(&self, workspace_id: &str) -> Option<Vec<reev_index::SessionSummary>>;
}
impl<F: Fn(&str) -> Option<Vec<reev_index::SessionSummary>> + Send + Sync> IndexProvider for F {
    fn summaries(&self, workspace_id: &str) -> Option<Vec<reev_index::SessionSummary>> {
        self(workspace_id)
    }
}

/// A v4 topic this hub serves.
#[derive(Debug, PartialEq, Eq)]
pub enum Topic<'a> {
    Conversation(&'a str),
    SessionsIndex(&'a str),
}
pub fn parse_topic(topic: &str) -> Result<Topic<'_>, (String, String)> {
    if let Some(w) = reev_index::parse_sessions_index_topic(topic) {
        return Ok(Topic::SessionsIndex(w));
    }
    session_of_topic(topic).map(Topic::Conversation)
}

/// One local workspace served by `reev/workspace/list` (REEV-only RPC, not a v4 method).
/// The hub serves local workspaces only; remote targets belong to the desktop relay host.
#[derive(Debug, Clone)]
pub struct WorkspaceInfo {
    pub workspace_path: String,
    /// Stable cross-device identity (e.g. `remote:ssh:dev:/path`); None for a plain local path.
    pub workspace_identity: Option<String>,
    /// Display label. None falls back to the directory name, then the full path.
    pub label: Option<String>,
}

/// One project served by `reev/project/list` (REEV-only RPC).
#[derive(Debug, Clone)]
pub struct ProjectInfo {
    pub id: String,
    /// Owning host; "local" for this hub's own projects.
    pub host_id: String,
    pub name: String,
    pub roots: Vec<ProjectRootInfo>,
    pub pinned: bool,
}

#[derive(Debug, Clone)]
pub struct ProjectRootInfo {
    pub root_path: String,
    pub position: u32,
    pub is_primary: bool,
}

/// The on-disk roots the hub reads but does not own. One object so that the maintenance pass and the
/// sessions index cannot disagree about where a session's files live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HubPaths {
    /// `<files>/agent/sessions`: one directory per session (`messages.jsonl`, `changes.json`, ...).
    pub sessions_root: std::path::PathBuf,
    /// `<files>/snapshots`: the rewind snapshot store.
    pub snapshots_dir: std::path::PathBuf,
    /// `<files>/attachments`: materialized attachment copies.
    pub attachments_dir: std::path::PathBuf,
}

impl HubPaths {
    pub fn new(
        sessions_root: impl Into<std::path::PathBuf>,
        snapshots_dir: impl Into<std::path::PathBuf>,
        attachments_dir: impl Into<std::path::PathBuf>,
    ) -> Self {
        Self { sessions_root: sessions_root.into(), snapshots_dir: snapshots_dir.into(), attachments_dir: attachments_dir.into() }
    }
}

#[derive(Clone)]
pub struct HubConfig {
    pub server: ServerConfig,
    pub profile: Profile,
    pub legacy_client_shapes: bool,
    pub executor: Arc<dyn CommandExecutor>,
    pub provider: Arc<dyn SessionProvider>,
    /// Stored sessions per workspace for `sessions-index/<workspaceId>`. None = empty index.
    pub index_provider: Option<Arc<dyn IndexProvider>>,
    pub publisher: PublisherOptions,
    /// Physical frame budget for encoding (None = protocol default).
    pub max_physical_frame_bytes: Option<usize>,
    /// Roots `reev/workspace/searchFiles` may index (canonicalized prefix match). Empty = deny all.
    pub allowed_roots: Vec<std::path::PathBuf>,
    /// Roots added at runtime (user-chosen folders); checked in addition to `allowed_roots`.
    pub dyn_allowed_roots: Option<Arc<dyn Fn() -> Vec<std::path::PathBuf> + Send + Sync>>,
    /// Plain-HTTP preview routes (`/api/v1/workspace-html`, `/api/v1/webview-proxy`); None = off.
    pub http: Option<crate::http_routes::HttpOptions>,
    /// Local workspaces served by `reev/workspace/list`. Empty = one default workspace
    /// synthesized from the first allowed root, else the process working directory.
    pub workspaces: Vec<WorkspaceInfo>,
    /// Projects served by `reev/project/list`. Local-only; `host_id` is normally "local".
    pub projects: Vec<ProjectInfo>,
    /// Path or identity of the active workspace (matched against `workspaces`).
    /// None = the first listed workspace is reported active.
    pub active_workspace: Option<String>,
    /// Optional observer of connection/RPC activity (conn_open, conn_close, refused, subscribe,
    /// resync, unsubscribe, command). Used by the Dart e2e harness; never required.
    /// Deterministic `epoch-1`, `epoch-2`... instead of time-stamped epochs (test harness).
    pub sequential_epochs: bool,
    pub on_event: Option<Arc<dyn Fn(Value) + Send + Sync>>,
    /// Host service channels served as `host/<channel>/<command>`.
    pub services: crate::services::ServiceRegistry,
    /// Server ping cadence (limits::WS_PING_INTERVAL_MS) and the silence after which a
    /// connection is closed (limits::WS_PONG_TIMEOUT_MS). Overridable for tests and for a
    /// slower cadence while a client is backgrounded.
    pub keepalive_ping_ms: u64,
    pub pong_timeout_ms: u64,
    /// Host source for `v4/conversation/fileChanges`: `(sessionId, row)` -> the result object.
    /// None = `fault.fileChanges.unsupported`.
    pub file_changes: Option<FileChangesFn>,
    /// Host source for `v4/conversation/fileRewindPreview`. Read-only by contract: answered from a
    /// preview path with no write in it, never from the apply command.
    pub file_rewind_preview: Option<FileRewindPreviewFn>,
    /// Whether a rewind is possible in this process: `actions.canRewindFiles` is written on a turn
    /// header only when this answers true. None = the store never opened.
    pub can_rewind_files: Option<CanRewindFilesFn>,
    /// Host source for `v4/conversation/turnChanges`: `(sessionId, turnId?)` -> the result object,
    /// one turn's changes or the session summary. None = `fault.turnChanges.unsupported`.
    pub turn_changes: Option<TurnChangesFn>,
    /// Paired-device auth (remote mode). None = only the hub token is accepted and the
    /// `/api/v1/pair/redeem` endpoint is off.
    pub devices: Option<Arc<reev_services::device_auth::DeviceAuthStore>>,
    /// Called (outside the hub lock) after the engine writes session metadata to the sessions
    /// index, i.e. after a session write. Used for the debounced search re-sync.
    pub on_session_write: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Directory for per-session seq-log checkpoints (`<dir>/<session>.chk.json`). When set, the epoch
    /// and seq log survive a hub restart if the reloaded session matches the checkpoint (resume
    /// instead of a full snapshot). None = epochs are per process, as before.
    pub log_dir: Option<std::path::PathBuf>,
    /// Data directories the hub reads beside its own state (session stores, snapshots, attachment copies).
    /// None = anything that needs them is off. Set through [`HubConfig::with_paths`].
    pub paths: Option<Arc<HubPaths>>,
    /// Low-rate notifications (approval needed, run finished) for push relays (FCM / UnifiedPush) while
    /// the app is backgrounded. Also pushed as `host/event` on channel `notifications` to connections
    /// subscribed to it. Called under the hub lock: must not block or call back into the hub.
    pub notifier: Option<Arc<dyn Fn(Value) + Send + Sync>>,
    /// Max queued outbound bytes per connection before the queue is dropped and the client is
    /// resynced with a snapshot (see `ConnTx`).
    pub conn_queue_cap_bytes: usize,
}

/// Cap on retained events written per checkpoint (older ones fall off, raising the floor).
const CHECKPOINT_MAX_BYTES: usize = 4 * 1024 * 1024;
/// How long a closing connection may take to flush its close frame before the socket is dropped.
const CLOSE_GRACE_MS: u64 = 1000;
const CHECKPOINT_MIN_GAP: Duration = Duration::from_millis(1000);

fn chk_path(dir: &std::path::Path, sid: &str) -> std::path::PathBuf {
    let safe: String = sid.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    dir.join(format!("{safe}.chk.json"))
}

pub type FileChangesFn = Arc<dyn Fn(&str, &crate::frame::Row) -> Result<Value, (String, String)> + Send + Sync>;

/// Host source for `v4/conversation/fileRewindPreview`: `(sessionId, row)` -> what a rewind of that
/// row's turn would do, and nothing else. None = `fault.fileRewindPreview.unsupported`.
///
/// A second callback rather than a flag or a mode on `file_changes`, and not routed through any
/// command: a preview that can reach an apply is the defect this query exists to remove, so the two
/// must not share an entry point.
pub type FileRewindPreviewFn = Arc<dyn Fn(&str, &crate::frame::Row) -> Result<Value, (String, String)> + Send + Sync>;

/// Host answer to "can this build rewind files at all": the snapshot store opened at boot. Read when
/// a turn header is written, for `actions.canRewindFiles`. None = no rewinder.
pub type CanRewindFilesFn = Arc<dyn Fn() -> bool + Send + Sync>;

/// Host source for `v4/conversation/turnChanges`: `(sessionId, turnId?)` -> the result object.
/// None = `fault.turnChanges.unsupported`.
///
/// The payload holds two different answers and a client must not collapse them:
///
///   * `turnId` absent: `{"scope":"session", ...}` - the session-level summary. Asking without a
///     turn is not asking about an unknown turn; it is asking about the session, and it always
///     answers with the session's totals, which may legitimately be zero.
///   * `turnId` present: `{"scope":"turn","turnId":"...","known":true|false, ...}`. `known:false`
///     carries no counts at all - not zero counts - because the recorder never observed that turn
///     (another process recorded it, or this process restarted since). "I did not observe it" and
///     "it changed nothing" are different claims, and a client that defaults an absent answer to
///     zero renders the first as the second. Read `known` before reading any number.
pub type TurnChangesFn = Arc<dyn Fn(&str, Option<&str>) -> Result<Value, (String, String)> + Send + Sync>;

/// `v4/conversation/turnChanges` params -> `(sessionId, turnId?)`.
///
/// A `turnId` that is absent or null is "no turn": the session question. An empty or non-string
/// `turnId` is neither question and is refused, so a client cannot ask about a turn it failed to
/// name and be handed the session totals as if they were that turn's.
fn turn_changes_params(p: &Value) -> Result<(&str, Option<&str>), (String, String)> {
    let o = p.as_object().ok_or_else(|| invalid("params"))?;
    let sid = o.get("sessionId").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or_else(|| invalid("sessionId"))?;
    let turn = match o.get("turnId") {
        None | Some(Value::Null) => None,
        Some(Value::String(t)) if !t.trim().is_empty() => Some(t.trim()),
        _ => return Err(invalid("turnId")),
    };
    Ok((sid, turn))
}

impl HubConfig {
    /// Route v4 `sendText` / `stop` / `compact` / `resolveInteraction` to the engine behind
    /// `self.services` (call after `services` is set).
    pub fn with_engine_executor(mut self) -> Self {
        self.executor = Arc::new(crate::engine_executor::EngineExecutor {
            services: self.services.clone(),
            bridge: std::sync::Mutex::new(None),
        });
        self
    }

    /// The data directories this hub reads (see [`HubPaths`]).
    pub fn with_paths(mut self, paths: Arc<HubPaths>) -> Self {
        self.paths = Some(paths);
        self
    }

    pub fn new(server: ServerConfig) -> Self {
        Self {
            server,
            profile: Profile::Replayable,
            legacy_client_shapes: false,
            executor: Arc::new(DefaultExecutor),
            provider: Arc::new(|id: &str| Some(SessionSeed::empty(id))),
            index_provider: None,
            publisher: PublisherOptions::default(),
            max_physical_frame_bytes: None,
            allowed_roots: vec![],
            dyn_allowed_roots: None,
            http: None,
            workspaces: vec![],
            projects: vec![],
            active_workspace: None,
            sequential_epochs: false,
            on_event: None,
            services: crate::services::ServiceRegistry::with_defaults(),
            keepalive_ping_ms: crate::limits::WS_PING_INTERVAL_MS,
            pong_timeout_ms: crate::limits::WS_PONG_TIMEOUT_MS,
            file_changes: None,
            file_rewind_preview: None,
            can_rewind_files: None,
            turn_changes: None,
            devices: None,
            on_session_write: None,
            log_dir: None,
            paths: None,
            notifier: None,
            conn_queue_cap_bytes: 4 << 20,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tamper {
    /// Flip a data byte of the first fragment (only the crc32 check can catch it).
    Corrupt,
    /// Emit a schema-invalid delta (deterministic content fault).
    InvalidFrame,
}

/// Fault-injection options for [`Hub::ingest`] (test harness only).
#[derive(Debug, Clone, Default)]
pub struct IngestOpts {
    /// Record the event but lose its live delivery (creates a client-visible gap).
    pub hidden: bool,
    pub max_physical_frame_bytes: Option<usize>,
    pub tamper: Option<Tamper>,
}

enum Out {
    /// Event / frame text, counted against the queue cap.
    Text(String),
    /// RPC response: control traffic, never dropped by a generation bump.
    Reply(String),
    /// Raw control frame (ping / pong).
    Raw(Ws),
    /// Everything after this is a deflate stream.
    Compress,
    Close,
}

/// Per-connection outbound queue with a byte cap. A client that stops reading no longer grows hub
/// memory without bound: past the cap the stale queue is dropped (generation bump) and the
/// conversation subscription is forced to a fresh snapshot; a second overflow before the client
/// drained below half the cap closes the connection.
#[derive(Clone)]
struct ConnTx {
    tx: tokio::sync::mpsc::UnboundedSender<(u64, Out)>,
    queued: Arc<std::sync::atomic::AtomicUsize>,
    gen: Arc<std::sync::atomic::AtomicU64>,
    strike: Arc<std::sync::atomic::AtomicBool>,
    /// Fired on any close request. The read/keepalive loop watches it, so a close does not depend
    /// on the (possibly stalled) write pump draining the queue.
    kill: Arc<tokio::sync::Notify>,
    cap: usize,
}

enum FrameSend {
    Sent,
    /// Queue was over the cap: stale frames dropped, caller must schedule a snapshot.
    Resync,
    /// Still over the cap after a resync: connection is being closed.
    Close,
}

impl ConnTx {
    fn new(cap: usize) -> (Self, tokio::sync::mpsc::UnboundedReceiver<(u64, Out)>) {
        let (tx, rx) = unbounded_channel();
        (
            Self { tx, queued: Arc::default(), gen: Arc::default(), strike: Arc::default(), kill: Arc::default(), cap },
            rx,
        )
    }
    #[allow(dead_code)]
    fn queued_bytes(&self) -> usize {
        self.queued.load(Ordering::SeqCst)
    }
    /// Control and lossy events. Text is dropped while the queue is over the cap.
    fn send(&self, out: Out) -> Result<(), ()> {
        let g = self.gen.load(Ordering::SeqCst);
        if let Out::Text(t) = &out {
            let q = self.queued.load(Ordering::SeqCst);
            if q > 0 && q + t.len() > self.cap {
                return Ok(());
            }
            self.queued.fetch_add(t.len(), Ordering::SeqCst);
        }
        if matches!(out, Out::Close) {
            self.kill.notify_one();
        }
        self.tx.send((g, out)).map_err(|_| ())
    }
    fn frames(&self, texts: Vec<String>, allow_resync: bool) -> FrameSend {
        let total: usize = texts.iter().map(String::len).sum();
        let q = self.queued.load(Ordering::SeqCst);
        if q > 0 && q + total > self.cap {
            if !allow_resync || self.strike.swap(true, Ordering::SeqCst) {
                let _ = self.tx.send((self.gen.load(Ordering::SeqCst), Out::Close));
                self.kill.notify_one();
                return FrameSend::Close;
            }
            self.gen.fetch_add(1, Ordering::SeqCst);
            self.queued.store(0, Ordering::SeqCst);
            return FrameSend::Resync;
        }
        let g = self.gen.load(Ordering::SeqCst);
        self.queued.fetch_add(total, Ordering::SeqCst);
        for t in texts {
            let _ = self.tx.send((g, Out::Text(t)));
        }
        FrameSend::Sent
    }
    /// Writer side: false = frame belongs to a dropped generation, skip it.
    fn on_dequeue(&self, gen: u64, out: &Out) -> bool {
        if matches!(out, Out::Text(_)) && gen < self.gen.load(Ordering::SeqCst) {
            return false;
        }
        if let Out::Text(t) = out {
            let _ = self.queued.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |q| Some(q.saturating_sub(t.len())));
            if self.queued.load(Ordering::SeqCst) < self.cap / 2 {
                self.strike.store(false, Ordering::SeqCst);
            }
        }
        true
    }
}

struct State {
    sessions: HashMap<String, ConversationPublisher>,
    conns: HashMap<u64, ConnTx>,
    subs: HashMap<u64, std::collections::HashSet<String>>,
    post: HashMap<u64, Vec<(String, Reservation)>>,
    index: HashMap<String, reev_index::SessionsIndexPublisher>,
    index_post: HashMap<u64, Vec<(String, reev_index::Reservation)>>,
    /// session id -> workspace id (learned from the engine), for index upserts
    session_ws: HashMap<String, String>,
    inbox: CommandInbox,
    epoch_n: u64,
    chk_seq: HashMap<String, u64>,
    chk_at: HashMap<String, Instant>,
    withhold: bool,
    refuse: bool,
    /// Per-connection opt-in bandwidth features (negotiated by `reev/bandwidth/negotiate`).
    bw: HashMap<u64, crate::bandwidth::Bw>,
    blobs: crate::bandwidth::BlobStore,
}

/// (control.phase, pending interaction ids) of a session, for notification diffs.
fn notify_probe(p: &ConversationPublisher) -> (String, Vec<String>) {
    let phase = p.state_value("control").and_then(|c| c["phase"].as_str()).unwrap_or("").to_string();
    let ids = p
        .state_value("pendingInteractions")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|i| i["interactionId"].as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    (phase, ids)
}

/// Elide big tool outputs inside any frame/rows JSON for a lazy connection.
fn elide_value(v: &mut Value, bw: &crate::bandwidth::Bw, store: &mut crate::bandwidth::BlobStore) {
    match v {
        Value::Object(o) => {
            if o.contains_key("rowId") && o.get("output").map_or(false, |x| x.get("text").is_some()) {
                crate::bandwidth::elide_row(v, bw.max_inline, bw.preview, store);
                return;
            }
            for x in o.values_mut() {
                elide_value(x, bw, store);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(|x| elide_value(x, bw, store)),
        _ => {}
    }
}

/// Defaults: inline up to 2 KiB of tool output, 512 B head preview.
pub const BANDWIDTH_NEGOTIATE: &str = "reev/bandwidth/negotiate";
pub const BLOB_RANGE: &str = "reev/blob/range";

/// Wakes the flush ticker when a publisher gains buffered work.
static WAKE: tokio::sync::Notify = tokio::sync::Notify::const_new();
const IDLE_TICK_MS: u64 = 250;

#[derive(Clone)]
pub struct Hub {
    st: Arc<Mutex<State>>,
    uploads: Arc<Mutex<crate::attachments::UploadStore>>,
    fsx: Arc<Mutex<crate::fsearch::IndexCache>>,
    cfg: Arc<HubConfig>,
    /// `State::refuse` mirrored here so the accept loop never waits on the state lock: a stuck lock
    /// must not stop new connections (that turned a deadlock into a relaunch-only failure).
    refuse: Arc<std::sync::atomic::AtomicBool>,
}

/// REEV-specific (not a v4 method in the original): host fileService.searchWorkspaceFiles.
pub const SEARCH_FILES: &str = "reev/workspace/searchFiles";
/// REEV-specific (not v4 methods in the original): workspace/project inventory RPCs.
/// `reev/workspace/list {}` -> `{workspaces:[{workspacePath, workspaceIdentity?, label, kind, connectionState?}], activeWorkspaceKey?}`
/// `reev/project/list {}`   -> `{projects:[{id, hostId, name, roots:[{rootPath,position,isPrimary}], pinned}]}`
pub const WORKSPACE_LIST: &str = "reev/workspace/list";
pub const PROJECT_LIST: &str = "reev/project/list";

thread_local! {
    /// Depth of engine-command execution on this thread while the hub state lock is held.
    /// The engine emits synchronously inside `executor.execute`, and the event sink below feeds
    /// those events back into the same state mutex; locking a std mutex twice on one thread hangs
    /// forever (no panic, no timeout), which froze every request and the accept loop. Emits seen
    /// while this is non-zero are queued and fed right after the command returns, still under the
    /// lock, so their order relative to the command is unchanged.
    static IN_COMMAND: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static DEFERRED: std::cell::RefCell<Vec<Box<dyn FnOnce(&mut State)>>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Marks the span where `Hub::handle` holds the state lock across an engine command.
struct InCommand;
impl InCommand {
    fn enter() -> Self {
        IN_COMMAND.with(|d| d.set(d.get() + 1));
        Self
    }
}
impl Drop for InCommand {
    fn drop(&mut self) {
        IN_COMMAND.with(|d| d.set(d.get().saturating_sub(1)));
    }
}
fn in_command() -> bool {
    IN_COMMAND.with(|d| d.get() > 0)
}

/// Queue one ingest for after the running command returns (see `IN_COMMAND`). The closure takes the
/// state it must feed into: the drain runs on the thread that already holds the state lock, so it
/// must use that same guard instead of locking again.
fn defer_feed(f: impl FnOnce(&mut State) + 'static) {
    DEFERRED.with(|q| q.borrow_mut().push(Box::new(f)));
}

/// Run the ingests queued by emits that happened inside the command we just ran.
fn drain_deferred(g: &mut State) {
    let items: Vec<Box<dyn FnOnce(&mut State)>> = DEFERRED.with(|q| std::mem::take(&mut *q.borrow_mut()));
    for f in items {
        f(g);
    }
}

/// Broadcast one `host/event` frame to the connections subscribed to `channel`. Runs either with a
/// guard the caller holds or, from a command, at the command's end through the same guard.
fn broadcast_host_event(g: &mut State, channel: &str, text: String) {
    for (conn, tx) in g.conns.iter() {
        if g.subs.get(conn).map_or(false, |s| s.contains(channel) || (channel == "model" && s.contains("zcode-session"))) {
            let _ = tx.send(Out::Text(text.clone()));
        }
    }
}

/// Ingest bridge output for `sid` (creating an empty projection if the provider has none).
fn feed(
    st: &Arc<Mutex<State>>,
    cfg: &Arc<HubConfig>,
    sid: &str,
    f: impl FnOnce(u64, Option<&str>) -> Option<Vec<Vec<Delta>>>,
) {
    let mut g = st.lock().unwrap_or_else(|e| e.into_inner());
    feed_locked(&mut g, cfg, sid, f);
}

/// `feed` over a state guard the caller already holds (the command path drains deferred ingests
/// while it still holds the lock; re-locking it on the same thread would hang).
fn feed_locked(
    g: &mut State,
    cfg: &Arc<HubConfig>,
    sid: &str,
    f: impl FnOnce(u64, Option<&str>) -> Option<Vec<Vec<Delta>>>,
) {
    if g.ensure_session(cfg, sid).is_err() {
        g.epoch_n += 1;
        let epoch = new_epoch(cfg, g.epoch_n);
        g.sessions.insert(
            sid.into(),
            ConversationPublisher::new(SessionSeed::empty(sid), epoch, cfg.publisher.clone()),
        );
    }
    let (next, last) = {
        let p = &g.sessions[sid];
        let last = p.rows().iter().rev().find_map(|r| {
            (r.kind == crate::frame::RowKind::UserInput)
                .then(|| r.rest.get("text").and_then(Value::as_str).map(str::to_string))
                .flatten()
        });
        (p.next_row_id(), last)
    };
    if let Some(evs) = f(next, last.as_deref()) {
        let _ = g.ingest(cfg, sid, evs, &IngestOpts::default());
    }
}

/// Derive the sessions-index summary of `sid` from its conversation projection and publish it, then
/// fire [`HubConfig::on_session_write`] (outside the hub lock) when the index actually changed. The
/// hook is what a debounced search re-sync hangs off, and this is the per-session write path the
/// engine events land on; it used to fire only from `publish_index`, which nothing on this path calls.
fn index_sync(st: &Arc<Mutex<State>>, cfg: &Arc<HubConfig>, sid: &str, read: &Value) {
    if index_sync_locked(st, cfg, sid, read) {
        if let Some(h) = &cfg.on_session_write {
            h();
        }
    }
}

/// [`index_sync`] under the hub lock; returns whether the sessions index changed.
/// `read` is the engine's readSession result (workspace key, created time), `Null` when unavailable.
/// The index's pending fact carries the same clock the pane draws. The items come from the v4 snapshot the
/// bridge writes, so this reads the field out of that array instead of rebuilding it: `AutoResolution`
/// (reev-index/src/types.rs:63-87) is the union the sidebar reads, tagged on `state`, and it is deserialized
/// rather than hand-built so the two shapes cannot drift.
///
/// Absent stays absent. A missing or unreadable clock is `None`, which `types.rs:93` skips serializing, so the
/// key is left out of the index - not written as an empty map, which the sidebar would read as a countdown with
/// no `deadlineAt` and ring from null.
/// Which session events rebuild the sidebar's index row. The index is not refreshed for every event, so a field
/// that only ever changes on an event missing from this list reaches the index once and then freezes - which is
/// exactly how the dock behaved before the refresh arm existed. `userInput.autoResolution` is the event that
/// carries a clock moving hiddenGrace -> visibleCountdown -> snoozed, so it belongs here beside the two
/// userInput.requested/resolved arms that create and clear the item.
fn refreshes_index_on(ty: &str) -> bool {
    matches!(ty, "session.titleUpdated" | "permission.requested" | "permission.resolved"
        | "userInput.requested" | "userInput.resolved" | "userInput.autoResolution")
}

fn pending_auto_resolution(item: &Value) -> Option<AutoResolution> {
    let clock = item.get("autoResolution")?;
    if clock.is_null() {
        return None;
    }
    serde_json::from_value(clock.clone()).ok()
}

fn pending_facts(state: &Map<String, Value>) -> Vec<PendingFact> {
    state.get("pendingInteractions").and_then(Value::as_array).map(|a| a.iter().filter_map(|i| {
        Some(PendingFact {
            interaction_id: i["interactionId"].as_str()?.to_string(),
            kind: if i["kind"] == "userInput" { PendingKind::UserInput } else { PendingKind::Permission },
            tool_name: i["payload"]["toolName"].as_str().map(str::to_string),
            has_payload: true,
            auto_resolution: pending_auto_resolution(i),
        })
    }).collect()).unwrap_or_default()
}

fn index_sync_locked(st: &Arc<Mutex<State>>, cfg: &Arc<HubConfig>, sid: &str, read: &Value) -> bool {
    use reev_index::{ConversationFacts, SessionPhase, SummaryExtra, TitleSource};
    let mut g = st.lock().unwrap_or_else(|e| e.into_inner());
    let ws = match g.session_ws.get(sid) {
        Some(w) => w.clone(),
        None => {
            let w = read["session"]["workspace"]["workspaceKey"]
                .as_str()
                .or_else(|| read["session"]["workspace"]["workspacePath"].as_str())
                .map(str::to_string);
            match w {
                Some(w) if !w.is_empty() => {
                    g.session_ws.insert(sid.to_string(), w.clone());
                    w
                }
                _ => return false,
            }
        }
    };
    if g.ensure_index(cfg, &ws).is_err() {
        return false;
    }
    // A child run is one conversation with its parent, so it gets no row of its own. The reference marks these
    // kinds auxiliary (packages/shared/src/zcode-protocol-legacy-types.ts:96, `isAuxiliarySessionKind`), its
    // sidebar-isolation e2e asserts a child has no row, and the child stays reachable where the reference puts
    // it: under `session/subagents` and from the parent's own tool row. An earlier build published a nested row
    // for the child and then dropped the guard that refused one; a nested row is still a row, so the guard is
    // back and it also removes a row a previous build left behind. The test is `sessionKind`, the label
    // `SessionMeta::kind_label` prints on every surface, never the lineage: a fork carries a parent and is a
    // root the user owns, so it answers "fork" and keeps its row.
    if read["session"]["sessionKind"].as_str() == Some("subagent") {
        let removed = g.index.get_mut(&ws).map(|i| i.remove_session(sid)).unwrap_or(false);
        if removed {
            g.flush_index(cfg);
        }
        return removed;
    }
    let Some(p) = g.sessions.get(sid) else { return false };
    let state = &p.snapshot().state;
    let phase = match state["control"]["phase"].as_str() {
        Some("prewarming") => SessionPhase::Prewarming,
        Some("running") => SessionPhase::Running,
        Some("completedSuccess") => SessionPhase::CompletedSuccess,
        Some("completedInterrupted") => SessionPhase::CompletedInterrupted,
        Some("error") => SessionPhase::Error,
        _ => SessionPhase::Draft,
    };
    let title = state["meta"]["title"].as_str().filter(|t| !t.is_empty() && *t != sid).map(str::to_string)
        .or_else(|| read["session"]["title"].as_str().map(str::to_string)).unwrap_or_default();
    let title_source = match state["meta"]["titleSource"].as_str() {
        Some("custom") => TitleSource::Custom,
        Some("generated") => TitleSource::Generated,
        _ => TitleSource::Default,
    };
    let pending = pending_facts(state);
    // Empty drafts (prewarmed per launch, never used) stay out of the sidebar index; real sessions are untouched.
    if p.rows().is_empty() && matches!(phase, SessionPhase::Draft | SessionPhase::Prewarming) && pending.is_empty() {
        let removed = g.index.get_mut(&ws).map(|i| i.remove_session(sid)).unwrap_or(false);
        if removed {
            g.flush_index(cfg);
        }
        return removed;
    }
    let has_bg = state["backgroundWorks"].as_array().map_or(false, |a| a.iter().any(|w| w["status"] == "running"));
    let last_text = p.rows().iter().rev().find_map(|r| {
        (r.kind == crate::frame::RowKind::AssistantText)
            .then(|| r.rest.get("text").and_then(Value::as_str).filter(|t| !t.trim().is_empty()).map(str::to_string))
            .flatten()
    });
    let change_summary = read_change_summary(cfg, sid);
    let facts = ConversationFacts {
        session_id: sid.to_string(),
        title,
        title_source,
        phase,
        session_ended: false,
        has_background_work: has_bg,
        workflow_activity: None,
        pending,
        goal_status: None,
        change_summary,
        last_assistant_text: last_text,
    };
    let now = now_ms() as i64;
    let created = read["session"]["createdAt"].as_i64().or_else(|| read["session"]["time"]["created"].as_i64()).unwrap_or(now);
    let mut extra = SummaryExtra::new(created, now);
    // The parent a child run hangs from. Without it a child row would be a root in the sidebar, which is worse
    // than no row: the divergence above is only worth taking if the nesting works.
    extra.parent_session_id = parent_session_of(read);
    extra.pinned = read["session"]["pinned"].as_bool().unwrap_or(false);
    extra.archived = read["session"]["archived"].as_bool().unwrap_or(false);
    extra.last_outcome = match phase {
        SessionPhase::CompletedSuccess => Some(reev_index::LastOutcome::Completed),
        SessionPhase::CompletedInterrupted => Some(reev_index::LastOutcome::Interrupted),
        SessionPhase::Error => Some(reev_index::LastOutcome::Error),
        _ => None,
    };
    WAKE.notify_one();
    if g.index.get_mut(&ws).unwrap().ingest_conversation(&facts, &extra) {
        g.flush_index(cfg);
        return true;
    }
    false
}

/// The parent a child run hangs from, as the engine's readSession reports it. Empty and absent are the same
/// answer here: no parent.
fn parent_session_of(read: &Value) -> Option<String> {
    read["session"]["parentSessionId"].as_str().filter(|s| !s.is_empty()).map(str::to_string)
}

/// The change summary the recorder persists next to the transcript (`<sessions_root>/<session_id>/changes.json`).
/// Absent when the session recorded no edits, or when the hub was built without paths - never a zero summary
/// standing in for an unknown. One small-file read per session write; measured as noise next to the recorder's
/// own rewrite on every edit, and it stays a plain read rather than a callback from the recorder into the hub.
fn read_change_summary(cfg: &HubConfig, sid: &str) -> Option<reev_index::ChangeSummary> {
    let paths = cfg.paths.as_ref()?;
    let body = std::fs::read(paths.sessions_root.join(sid).join(reev_agent_core::filechanges::CHANGES_FILE)).ok()?;
    serde_json::from_slice::<reev_index::ChangeSummary>(&body).ok()
}

fn new_epoch(cfg: &HubConfig, n: u64) -> String {
    if cfg.sequential_epochs {
        format!("epoch-{n}")
    } else {
        format!("epoch-{:x}-{n}", now_ms())
    }
}

type HResult = Result<Value, (String, String)>;
fn err(code: &str, msg: &str) -> (String, String) {
    (code.to_string(), msg.to_string())
}
fn invalid(msg: &str) -> (String, String) {
    err("proto.invalidPayload", msg)
}

fn check_keys(o: &Map<String, Value>, allowed: &[&str]) -> Result<(), (String, String)> {
    for k in o.keys() {
        if !allowed.contains(&k.as_str()) {
            return Err(invalid(&format!("unknown key {k}")));
        }
    }
    Ok(())
}

fn parse_base(v: &Value) -> Result<Base, (String, String)> {
    let o = v.as_object().ok_or_else(|| invalid("base"))?;
    check_keys(o, &["logEpoch", "seq"])?;
    let log_epoch = o
        .get("logEpoch")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| invalid("base.logEpoch"))?;
    let seq = o
        .get("seq")
        .and_then(Value::as_u64)
        .ok_or_else(|| invalid("base.seq"))?;
    Ok(Base {
        log_epoch: log_epoch.into(),
        seq,
    })
}

/// `workspaceIdentity.trim() || workspacePath` — same derivation as the TS
/// `resolveWebRemoteControlWorkspaceKey` and the Dart `WorkspaceEntry.workspaceKey`.
fn workspace_key(w: &WorkspaceInfo) -> String {
    match w.workspace_identity.as_deref().map(str::trim) {
        Some(i) if !i.is_empty() => i.to_string(),
        _ => w.workspace_path.clone(),
    }
}

fn workspace_value(w: &WorkspaceInfo) -> Value {
    let label = w
        .label
        .clone()
        .filter(|s| !s.is_empty())
        .or_else(|| {
            std::path::Path::new(&w.workspace_path)
                .file_name()
                .and_then(|n| n.to_str())
                .map(str::to_string)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_else(|| w.workspace_path.clone());
    let mut v = Map::new();
    v.insert(
        "workspacePath".into(),
        Value::String(w.workspace_path.clone()),
    );
    if let Some(i) = &w.workspace_identity {
        v.insert("workspaceIdentity".into(), Value::String(i.clone()));
    }
    v.insert("label".into(), Value::String(label));
    v.insert("kind".into(), Value::String("local".into()));
    // Served by the live hub that is answering: the local workspace is online by definition.
    v.insert("connectionState".into(), Value::String("online".into()));
    Value::Object(v)
}

fn project_value(p: &ProjectInfo) -> Value {
    json!({
        "id": p.id,
        "hostId": p.host_id,
        "name": p.name,
        "roots": p.roots.iter().map(|r| json!({
            "rootPath": r.root_path,
            "position": r.position,
            "isPrimary": r.is_primary,
        })).collect::<Vec<_>>(),
        "pinned": p.pinned,
    })
}

fn session_of_topic(topic: &str) -> Result<&str, (String, String)> {
    topic
        .strip_prefix("conversation/")
        .filter(|s| !s.is_empty())
        .ok_or_else(|| invalid(&format!("Unsupported topic: {topic}")))
}

/// Write one session's checkpoint: create the directory, write a temp file, rename over the old one.
/// Returns the io error rather than swallowing it - the caller decides, and it logs it.
fn write_checkpoint(dir: &std::path::Path, sid: &str, body: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let path = chk_path(dir, sid);
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, body)?;
    std::fs::rename(&tmp, &path)
}

impl State {
    fn ensure_session(&mut self, cfg: &HubConfig, sid: &str) -> Result<(), (String, String)> {
        if self.sessions.contains_key(sid) {
            return Ok(());
        }
        let seed = cfg
            .provider
            .load(sid)
            .ok_or_else(|| err("fault.subscribe.resumeFailed", "session unavailable"))?;
        self.epoch_n += 1;
        let epoch = new_epoch(cfg, self.epoch_n);
        let mut p = ConversationPublisher::new(seed, epoch, cfg.publisher.clone());
        if let Some(dir) = &cfg.log_dir {
            let restored = std::fs::read_to_string(chk_path(dir, sid))
                .ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                .map_or(false, |c| p.restore(&c));
            if restored {
                self.chk_seq.insert(sid.to_string(), p.seq());
            }
        }
        self.sessions.insert(sid.into(), p);
        Ok(())
    }

    /// Write the checkpoint of any session whose seq moved since the last write (rate limited).
    fn persist_checkpoints(&mut self, cfg: &HubConfig) {
        let Some(dir) = &cfg.log_dir else { return };
        let now = Instant::now();
        for (sid, p) in &self.sessions {
            if self.chk_seq.get(sid) == Some(&p.seq()) {
                continue;
            }
            if self.chk_at.get(sid).map_or(false, |t| now.duration_since(*t) < CHECKPOINT_MIN_GAP) {
                continue;
            }
            let body = p.checkpoint(CHECKPOINT_MAX_BYTES).to_string();
            match write_checkpoint(dir, sid, &body) {
                Ok(()) => {
                    self.chk_seq.insert(sid.clone(), p.seq());
                }
                // A checkpoint that cannot be written is not fatal - the next start rebuilds from the
                // message log - but it must not be silent: unlogged, "resume instead of a full snapshot"
                // is an assumption nobody can check, and a disk-full device would look like a working one.
                Err(e) => log::warn!(target: "REEV", "REEV_CHECKPOINT_FAILED sid={sid} err={e}"),
            }
            self.chk_at.insert(sid.clone(), now);
        }
    }

    fn ensure_index(&mut self, cfg: &HubConfig, ws: &str) -> Result<(), (String, String)> {
        if self.index.contains_key(ws) {
            return Ok(());
        }
        let seed = match &cfg.index_provider {
            Some(p) => p
                .summaries(ws)
                .ok_or_else(|| err("fault.subscribe.resumeFailed", "workspace unavailable"))?,
            None => vec![],
        };
        self.epoch_n += 1;
        let epoch = new_epoch(cfg, self.epoch_n);
        let mut p = reev_index::SessionsIndexPublisher::new(ws, epoch, || now_ms() as i64);
        // The session store root the hub already holds: the index reports each session's file paths from it, so
        // no surface has to rebuild the directory rule.
        if let Some(paths) = cfg.paths.as_ref() {
            p.set_sessions_root(paths.sessions_root.clone());
        }
        for s in seed {
            p.seed(s);
        }
        self.index.insert(ws.to_string(), p);
        Ok(())
    }

    fn index_conn(conn: u64) -> String {
        format!("conn-{conn}")
    }

    /// Encode an index reservation to wire frames, send them, then commit.
    fn deliver_index(&mut self, cfg: &HubConfig, ws: &str, r: reev_index::Reservation) {
        let Some(p) = self.index.get_mut(ws) else { return };
        let Some(conn) = p
            .connection_id_for_subscription(&r.frame.subscription_id)
            .and_then(|c| c.strip_prefix("conn-"))
            .and_then(|c| c.parse::<u64>().ok())
        else {
            return;
        };
        let Some(tx) = self.conns.get(&conn) else { return };
        let kind = match r.delivery_kind {
            reev_index::DeliveryKind::Initial => crate::wire::DeliveryKind::Initial,
            reev_index::DeliveryKind::Online => crate::wire::DeliveryKind::Online,
            reev_index::DeliveryKind::Recovery => crate::wire::DeliveryKind::Recovery,
        };
        let frame = serde_json::to_value(&r.frame).expect("index frame serializes");
        let wires = encode_topic_wire_frames(
            &frame,
            &EncodeOptions {
                delivery_kind: kind,
                topic: r.frame.topic.clone(),
                subscription_id: r.frame.subscription_id.clone(),
                logical_frame_id: r.logical_frame_id.clone(),
                logical_frame_ordinal: r.logical_frame_ordinal,
                max_physical_frame_bytes: cfg.max_physical_frame_bytes,
                max_assembly_bytes: None,
                measure: &default_measure,
            },
        );
        let Ok(wires) = wires else { return };
        let texts: Vec<String> = wires
            .iter()
            .map(|w| json!({"event": rpc::event::FRAME, "payload": w.to_value()}).to_string())
            .collect();
        if let FrameSend::Sent = tx.frames(texts, false) {
            p.commit(&r);
        }
    }

    fn flush_index(&mut self, cfg: &HubConfig) {
        let wss: Vec<String> = self.index.keys().cloned().collect();
        for ws in wss {
            let ids = self.index[&ws].subscription_ids();
            for id in ids {
                let r = self.index.get_mut(&ws).and_then(|p| p.reserve_flush(&id));
                if let Some(r) = r {
                    self.deliver_index(cfg, &ws, r);
                }
            }
        }
    }

    /// Encode a reservation to wire frames, send them to the owning connection, then commit.
    fn deliver(&mut self, cfg: &HubConfig, sid: &str, r: Reservation, o: &IngestOpts) {
        let Some(p) = self.sessions.get_mut(sid) else {
            return;
        };
        let Some(conn) = p.connection_of(&r.subscription_id) else {
            return;
        };
        let mut frame = r.frame.clone();
        if o.tamper == Some(Tamper::InvalidFrame) {
            frame["payload"] = json!({"kind": "deltas", "deltas": [{"op": "row.delta", "rowId": 1, "path": "bogus", "append": ""}]});
        }
        if let Some(bw) = self.bw.get(&conn).copied().filter(|b| b.lazy) {
            elide_value(&mut frame, &bw, &mut self.blobs);
        }
        let max = o.max_physical_frame_bytes.or(cfg.max_physical_frame_bytes);
        let wires = encode_topic_wire_frames(
            &frame,
            &EncodeOptions {
                delivery_kind: r.kind,
                topic: r.topic.clone(),
                subscription_id: r.subscription_id.clone(),
                logical_frame_id: r.logical_frame_id.clone(),
                logical_frame_ordinal: r.logical_frame_ordinal,
                max_physical_frame_bytes: max,
                max_assembly_bytes: None,
                measure: &default_measure,
            },
        );
        let Ok(wires) = wires else {
            p.abort(&r);
            return;
        };
        let tx = self.conns.get(&conn);
        let Some(tx) = tx else {
            p.abort(&r);
            return;
        };
        let mut texts: Vec<String> = Vec::new();
        for (i, w) in wires.iter().enumerate() {
            let mut v = w.to_value();
            if o.tamper == Some(Tamper::Corrupt) && i == 0 && v["kind"] == "fragment" {
                let d = v["dataBase64"].as_str().unwrap_or("").to_string();
                let flip = if d.starts_with('A') { "B" } else { "A" };
                v["dataBase64"] = json!(format!("{flip}{}", d.get(1..).unwrap_or("")));
            }
            texts.push(json!({"event": rpc::event::FRAME, "payload": v}).to_string());
        }
        match tx.frames(texts, true) {
            FrameSend::Sent => { p.commit(&r); }
            send => {
                // Slow consumer: a fresh snapshot replaces what was dropped. Observability for
                // the stress harness; note the snapshot/Close share the stalled conn pipe, so
                // the client may never observe either (see SOAK_PLAN scenario D).
                if let Some(f) = &cfg.on_event {
                    f(json!({
                        "ev": "conn_queue_drop",
                        "conn": conn,
                        "kind": if matches!(&send, FrameSend::Resync) { "resync" } else { "close" },
                    }));
                }
                p.abort(&r);
            }
        }
    }

    fn flush_session(
        &mut self,
        cfg: &HubConfig,
        sid: &str,
        due_only: Option<Instant>,
        o: &IngestOpts,
    ) {
        let ids = match (self.sessions.get(sid), due_only) {
            (Some(p), Some(now)) => p.due_flushes(now),
            (Some(p), None) => p.subscription_ids(),
            _ => return,
        };
        for id in ids {
            let r = self
                .sessions
                .get_mut(sid)
                .and_then(|p| p.reserve_flush(&id));
            if let Some(r) = r {
                self.deliver(cfg, sid, r, o);
            }
        }
    }

    fn ingest(
        &mut self,
        cfg: &HubConfig,
        sid: &str,
        events: Vec<Vec<Delta>>,
        o: &IngestOpts,
    ) -> Result<(), (String, String)> {
        self.ensure_session(cfg, sid)?;
        WAKE.notify_one();
        let now = Instant::now();
        let before = cfg.notifier.as_ref().map(|_| notify_probe(&self.sessions[sid]));
        let res = self.ingest_events(sid, events, o, now);
        if let Some(before) = before {
            self.notify_changes(cfg, sid, before);
        }
        res
    }

    fn notify_changes(&self, cfg: &HubConfig, sid: &str, before: (String, Vec<String>)) {
        let Some(f) = &cfg.notifier else { return };
        let Some(p) = self.sessions.get(sid) else { return };
        let (phase, ids) = notify_probe(p);
        let title = p.state_value("meta").and_then(|m| m["title"].as_str()).unwrap_or("").to_string();
        let mut out: Vec<Value> = vec![];
        if let Some(arr) = p.state_value("pendingInteractions").and_then(Value::as_array) {
            for it in arr {
                let id = it["interactionId"].as_str().unwrap_or("");
                if !id.is_empty() && ids.iter().any(|x| x == id) && !before.1.iter().any(|x| x == id) {
                    // The answer options, as ids and kinds only. A notification's Allow and Deny buttons have to
                    // carry the request's own optionIds - resolve_interaction looks the id up in that request's
                    // permission_options and refuses anything else - while the labels stay in the state, so a
                    // lock-screen notification cannot carry them. `toolName` and `options` live under `payload`:
                    // the row is {interactionId, kind, anchorRowId, createdAt, payload} (v4_bridge.rs:576-577).
                    let options: Vec<Value> = it["payload"]["options"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|o| Some(json!({"optionId": o["optionId"].as_str()?, "kind": o["kind"].as_str()?})))
                                .collect()
                        })
                        .unwrap_or_default();
                    out.push(json!({"kind": "approvalNeeded", "sessionId": sid, "interactionId": id,
                        "interactionKind": it["kind"], "toolName": it["payload"]["toolName"], "title": title,
                        "options": options}));
                }
            }
        }
        // A request that left pendingInteractions has been answered - in the app, by a notification tap, or
        // by its own timeout - and the notification carrying its Allow and Deny has to go with it. A control
        // that outlives its request reads as a broken app when it is tapped a minute later: the answer is
        // refused (interactionNotPending) and the user is told their tap was invalid. The id is the one the
        // notification was posted under, so exactly that notification is cancelled and never "every approval".
        for id in before.1.iter().filter(|x| !ids.iter().any(|y| y == *x)) {
            out.push(json!({"kind": "approvalResolved", "sessionId": sid, "interactionId": id}));
        }
        let finished = |p: &str| matches!(p, "completedSuccess" | "completedInterrupted" | "error");
        if before.0 == "running" && finished(&phase) {
            out.push(json!({"kind": "runCompleted", "sessionId": sid, "phase": phase, "title": title}));
        }
        for n in out {
            f(n.clone());
            let text = rpc::Message::Event {
                event: crate::services::HOST_EVENT.into(),
                payload: json!({"channel": "notifications", "event": n["kind"], "data": n}),
            }
            .to_json();
            for (conn, tx) in self.conns.iter() {
                if self.subs.get(conn).map_or(false, |s| s.contains("notifications")) {
                    let _ = tx.send(Out::Text(text.clone()));
                }
            }
        }
    }

    fn ingest_events(
        &mut self,
        sid: &str,
        events: Vec<Vec<Delta>>,
        o: &IngestOpts,
        now: Instant,
    ) -> Result<(), (String, String)> {
        for ev in events {
            self.sessions
                .get_mut(sid)
                .unwrap()
                .ingest(ev, o.hidden, now)
                .map_err(|e| match e {
                    PublishError::InvalidDelta(m) => invalid(&m),
                    PublishError::NotOwned => err("fault.subscription.notOwned", "not owned"),
                })?;
        }
        Ok(())
    }
}

impl Hub {
    pub fn new(cfg: HubConfig) -> Self {
        let cfg = Arc::new(cfg);
        // The row a surface draws and the `turnChanges` method answer from one recorder: both go
        // through the same `turn_changes` hook.
        let bridge = Arc::new(
            crate::v4_bridge::V4Bridge::new()
                .with_turn_changes(cfg.turn_changes.clone())
                .with_can_rewind_files(cfg.can_rewind_files.clone()),
        );
        let hub = Self {
            st: Arc::new(Mutex::new(State {
                sessions: HashMap::new(),
                conns: HashMap::new(),
                subs: HashMap::new(),
                post: HashMap::new(),
                index: HashMap::new(),
                index_post: HashMap::new(),
                session_ws: HashMap::new(),
                inbox: CommandInbox::default(),
                epoch_n: 0,
                chk_seq: HashMap::new(),
                chk_at: HashMap::new(),
                withhold: false,
                refuse: false,
                bw: HashMap::new(),
                blobs: Default::default(),
            })),
            uploads: Arc::new(Mutex::new(crate::attachments::UploadStore::from_env())),
            fsx: Arc::default(),
            cfg: cfg.clone(),
            refuse: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        };
        // Let the executor hand sendText metadata (input source) to the bridge before
        // engine events start flowing through the sink below.
        hub.cfg.executor.set_v4_bridge(&bridge);
        let st = hub.st.clone();
        hub.cfg.services.set_event_sink(Arc::new(move |channel, event, data| {
            // Engine events also feed the v4 conversation publisher.
            if channel == "zcode-session" {
                let sid = data["sessionId"].as_str().unwrap_or("").to_string();
                if event == "event" && data["event"]["type"] == "session.event" && !sid.is_empty() {
                    let ev = &data["event"]["event"];
                    let d = json!({"sessionId": sid, "event": ev});
                    if in_command() {
                        // this thread already holds the state lock: queue the feed for the command's end
                        let (cfg2, br2, sid2) = (cfg.clone(), bridge.clone(), sid.clone());
                        defer_feed(move |g: &mut State| feed_locked(g, &cfg2, &sid2, |next, last| br2.map(&d, next, last).map(|x| x.1)));
                    } else {
                        feed(&st, &cfg, &sid, |next, last| bridge.map(&d, next, last).map(|x| x.1));
                    }
                    // background jobs live in the engine projection: refresh after tool results / turn end
                    let ty = ev["type"].as_str().unwrap_or("");
                    let index_ty = refreshes_index_on(ty);
                    let bg_ty = (ty == "tool.updated" && ev["payload"]["kind"] == "result") || ty.starts_with("turn.");
                    if bg_ty || index_ty || ty == "turn.started" {
                        let (st2, cfg2, br2, sid2) = (st.clone(), cfg.clone(), bridge.clone(), sid.clone());
                        // off-thread: the engine may be mid-emit on this thread
                        std::thread::spawn(move || {
                            let r = cfg2.services.dispatch("host/zcode-session/readSession", json!({"sessionId": sid2}));
                            let read = match r {
                                Some(Ok(v)) => v,
                                _ => Value::Null,
                            };
                            if bg_ty && !read.is_null() {
                                let jobs = read["projection"]["backgroundJobs"].clone();
                                feed(&st2, &cfg2, &sid2, |_, _| br2.background_patch(&sid2, &jobs));
                            }
                            index_sync(&st2, &cfg2, &sid2, &read);
                        });
                    }
                } else if event == "telemetry" && !sid.is_empty() {
                    if in_command() {
                        let (cfg2, br2, sid2, fact) = (cfg.clone(), bridge.clone(), sid.clone(), data["fact"].clone());
                        defer_feed(move |g: &mut State| feed_locked(g, &cfg2, &sid2, |next, _| br2.map_fact(&sid2, &fact, next)));
                    } else {
                        feed(&st, &cfg, &sid, |next, _| bridge.map_fact(&sid, &data["fact"], next));
                    }
                }
            }
            let text = rpc::Message::Event {
                event: crate::services::HOST_EVENT.into(),
                payload: json!({"channel": channel, "event": event, "data": data}),
            }
            .to_json();
            if in_command() {
                // this thread already holds the state lock: broadcast at the command's end
                let ch = channel.to_string();
                defer_feed(move |g: &mut State| broadcast_host_event(g, &ch, text));
            } else {
                let mut g = st.lock().unwrap_or_else(|e| e.into_inner());
                broadcast_host_event(&mut g, channel, text);
            }
        }));
        // Service-originated commands (the bots channel admitting a group input as sendText)
        // take the same admission path a WS command takes: inbox, executor, effects. The
        // connection-scoped prelims (legacy unwrap, upload materialization, client check) are
        // wire-only and do not apply.
        let submit_hub = hub.clone();
        hub.cfg
            .services
            .set_command_submitter(Arc::new(move |raw: Value| {
                submit_hub.submit_command(raw).map_err(|(c, m)| format!("{c}: {m}"))
            }));
        hub
    }

    /// Shared command admission: draft-alias rewrite, session ensure, inbox admit + execute +
    /// settle, deferred feeds, effect ingest, createSession workspace memory, index sync.
    /// Rejected/stale/duplicate decisions are acks, not errors. The WS handler runs its
    /// connection-scoped prelims first, then calls this; [`Hub::submit_command`] only locks
    /// the state first.
    fn run_command_locked(&self, st: &mut State, mut raw: Value) -> Result<Value, (String, String)> {
        let cfg = &self.cfg;
        let mut sid = raw
            .get("sessionId")
            .and_then(Value::as_str)
            .map(str::to_string);
        if let Some(s) = &sid {
            // Draft-pane-id safety net: when a client (the mobile shell) addresses a command
            // to an id the engine did not adopt as-is (it created the session under a fresh
            // id and kept an alias), rewrite the command to the real session id so the stop
            // still reaches its turn instead of dying in an empty session. A plain miss
            // (engine never saw the id) leaves the command untouched and the inbox answers
            // it sessionNotFound as before.
            if !st.sessions.contains_key(s) {
                let real = cfg
                    .services
                    .dispatch("host/zcode-session/readSession", json!({"sessionId": s}))
                    .and_then(|r| r.ok())
                    .and_then(|v| {
                        v["sessionId"]
                            .as_str()
                            .or_else(|| v["session"]["sessionId"].as_str())
                            .or_else(|| v["projection"]["sessionId"].as_str())
                            .map(str::to_string)
                    })
                    .filter(|r| !r.is_empty() && r != s);
                if let Some(real) = real {
                    log::info!(target: "REEV", "REEV_V4_ACK alias sessionId {s} -> {real}");
                    raw["sessionId"] = json!(real.clone());
                    sid = Some(real);
                }
            }
            // known sessions only; an unknown id is answered by the inbox (sessionNotFound)
            if let Some(s) = &sid {
                let _ = st.ensure_session(cfg, s);
            }
        }
        let (ack, effects) = {
            let State {
                sessions,
                inbox,
                withhold,
                ..
            } = &mut *st;
            let session = sid.as_deref().and_then(|s| sessions.get(s));
            match inbox.admit(&raw, session) {
                Decision::Ack(a) => {
                    // logcat marker: inbox-level decisions (reject/stale/duplicate)
                    // never reach the executor, so the executor's markers miss them.
                    log::info!(
                        "REEV_V4_ACK cmd={} result={:?} reasonCode={}",
                        raw.get("type").and_then(Value::as_str).unwrap_or("unknown"),
                        a.status,
                        a.reason_code.as_deref().unwrap_or("-")
                    );
                    (a, None)
                }
                Decision::Execute(env, ack) => {
                    let esid = env.session_id.clone().unwrap_or_default();
                    let res: ExecResult = {
                        let _in_cmd = InCommand::enter();
                        match sessions.get(&esid) {
                            Some(pb) => cfg.executor.execute(&env, pb),
                            None => cfg.executor.execute_detached(&env),
                        }
                    };
                    let hidden = res.hidden || *withhold;
                    let events = res.events.clone();
                    let fin = inbox.settle(&env, ack, &res);
                    (fin, Some((esid, events, hidden)))
                }
            }
        };
        // emits the engine made during the command, fed now that it has returned: the queue
        // is drained here, on this thread, through the state guard already held
        drain_deferred(st);
        if let Some((esid, events, hidden)) = effects {
            let opts = IngestOpts {
                hidden,
                ..Default::default()
            };
            for ev in events {
                let _ = st.ingest(cfg, &esid, vec![ev], &opts);
            }
        }
        // Remember the workspace of a wire-created session so index_sync
        // can place it even when readSession is unavailable.
        if raw.get("type").and_then(Value::as_str) == Some("createSession") && ack.is_admitted() {
            let csid = ack.result.as_ref().and_then(|r| r.get("sessionId")).and_then(Value::as_str);
            let cws = raw.pointer("/payload/workspaceId").and_then(Value::as_str);
            if let (Some(c), Some(w)) = (csid, cws) {
                st.session_ws.insert(c.to_string(), w.to_string());
            }
        }
        // Sessions created/fed through the wire path must reach the
        // sessions-index (sidebar): the engine event hook only syncs on
        // title/turn/permission events, which never fire when the first
        // turn errors early (no model). Sync after an admitted sendText.
        if ack.is_admitted() && matches!(raw.get("type").and_then(Value::as_str), Some("sendText" | "setSessionPinned" | "setSessionArchived")) {
            if let Some(isid) = sid.clone() {
                // one coalesced sync worker per session (a burst of sends reuses the pending one)
                static PENDING: std::sync::OnceLock<Mutex<std::collections::HashSet<String>>> = std::sync::OnceLock::new();
                let pending = PENDING.get_or_init(|| Mutex::new(Default::default()));
                if pending.lock().unwrap_or_else(|e| e.into_inner()).insert(isid.clone()) {
                    let (st2, cfg2) = (self.st.clone(), self.cfg.clone());
                    std::thread::spawn(move || {
                        for delay_ms in [250u64, 2000] {
                            std::thread::sleep(Duration::from_millis(delay_ms));
                            let read = match cfg2.services.dispatch("host/zcode-session/readSession", json!({"sessionId": isid})) {
                                Some(Ok(v)) => v,
                                _ => Value::Null,
                            };
                            index_sync(&st2, &cfg2, &isid, &read);
                        }
                        if let Some(p) = PENDING.get() { p.lock().unwrap_or_else(|e| e.into_inner()).remove(&isid); }
                    });
                }
            }
        }
        serde_json::to_value(&ack)
            .map_err(|e| err("fault.command.executionFailed", &e.to_string()))
    }

    /// Connection-less command admission for service-originated envelopes: the same core a
    /// WS `v4/conversation/command` runs, without the connection-scoped prelims (no client
    /// check: the caller is trusted service code; no upload materialization: the caller
    /// builds its own payload). Callers must not hold the state lock.
    pub fn submit_command(&self, raw: Value) -> Result<Value, (String, String)> {
        let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        self.run_command_locked(&mut st, raw)
    }

    pub fn config(&self) -> &HubConfig {
        &self.cfg
    }

    // ── authoritative event entry (what the engine calls) ──

    /// Ingest one event for a session, delivering to subscribers on their flush window.
    pub fn publish(&self, sid: &str, deltas: Vec<Delta>) -> Result<(), (String, String)> {
        self.st
            .lock()
            .unwrap()
            .ingest(&self.cfg, sid, vec![deltas], &IngestOpts::default())
    }

    /// Ingest and flush every subscriber immediately with fault-injection options.
    pub fn ingest(
        &self,
        sid: &str,
        deltas: Vec<Delta>,
        o: IngestOpts,
    ) -> Result<(), (String, String)> {
        let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        st.ingest(&self.cfg, sid, vec![deltas], &o)?;
        if !o.hidden {
            st.flush_session(&self.cfg, sid, None, &o);
        }
        Ok(())
    }

    /// Mutate a workspace's sessions-index publisher (creating it from the index provider) and flush.
    pub fn publish_index<R>(
        &self,
        workspace_id: &str,
        f: impl FnOnce(&mut reev_index::SessionsIndexPublisher) -> R,
    ) -> Result<R, (String, String)> {
        let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        st.ensure_index(&self.cfg, workspace_id)?;
        let r = f(st.index.get_mut(workspace_id).unwrap());
        st.flush_index(&self.cfg);
        drop(st);
        if let Some(h) = &self.cfg.on_session_write {
            h();
        }
        Ok(r)
    }

    /// Test/read access to a workspace's index publisher.
    pub fn with_index<R>(&self, workspace_id: &str, f: impl FnOnce(&reev_index::SessionsIndexPublisher) -> R) -> Option<R> {
        self.st.lock().unwrap_or_else(|e| e.into_inner()).index.get(workspace_id).map(f)
    }

    /// New projection and epoch for a session (server restart / rehydrate).
    ///
    /// REVIEW GATE, read before giving this a production caller: it replaces a session's live projection
    /// with a fresh seed while the hub keeps running. Today nothing can do that - one `RUNTIME` per process
    /// (reev-android ffi), `start_json` refusing a second start, and `stop_all` dropping the whole
    /// `HubRuntime`, so an engine restart always takes the hub's `sessions` map with it and the seed path
    /// only ever runs after a real restart, where `seed_from_messages` normalizing "running" to idle is
    /// correct. Call this in place and that stops being true: a live run would be erased from the
    /// projection while the engine is still executing it, and the hub would need to ask the engine whether
    /// the session has a run in flight (`runLiveness`) instead of inferring it from a log with no end
    /// event. That is the condition on adding a caller here - not a patch to carry in advance.
    pub fn bump_epoch(&self, sid: &str) {
        let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        st.epoch_n += 1;
        let epoch = new_epoch(&self.cfg, st.epoch_n);
        if let Some(seed) = self.cfg.provider.load(sid) {
            match st.sessions.get_mut(sid) {
                Some(p) => p.rehydrate(seed, epoch, Instant::now()),
                None => {
                    st.sessions.insert(
                        sid.into(),
                        ConversationPublisher::new(seed, epoch, self.cfg.publisher.clone()),
                    );
                }
            }
        }
    }

    pub fn kill_connections(&self) {
        for tx in self.st.lock().unwrap_or_else(|e| e.into_inner()).conns.values() {
            let _ = tx.send(Out::Close);
        }
    }
    /// Test-harness: the next sendText without a held-queue disposition is rejected
    /// with `heldQueueDispositionRequired` (mock executor only).
    pub fn set_held_choice(&self, on: bool) {
        crate::publisher::HELD_CHOICE.store(on, std::sync::atomic::Ordering::SeqCst);
    }
    pub fn set_refuse(&self, on: bool) {
        self.refuse.store(on, std::sync::atomic::Ordering::SeqCst);
        self.st.lock().unwrap_or_else(|e| e.into_inner()).refuse = on;
    }
    /// Commands accepted from now on record their events but lose live delivery.
    pub fn set_withhold(&self, on: bool) {
        self.st.lock().unwrap_or_else(|e| e.into_inner()).withhold = on;
    }
    pub fn stats(&self) -> (usize, usize) {
        let st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        (
            st.conns.len(),
            st.sessions
                .values()
                .map(|p| p.subscription_ids().len())
                .sum(),
        )
    }
    /// Read access for tests and the example harness.
    pub fn with_session<R>(
        &self,
        sid: &str,
        f: impl FnOnce(&ConversationPublisher) -> R,
    ) -> Option<R> {
        self.st.lock().unwrap_or_else(|e| e.into_inner()).sessions.get(sid).map(f)
    }

    // ── network ──

    fn start_ticker(&self) {
        let hub = self.clone();
        tokio::spawn(async move {
            loop {
                let next = {
                    let mut st = hub.st.lock().unwrap_or_else(|e| e.into_inner());
                    let sids: Vec<String> = st.sessions.keys().cloned().collect();
                    let now = Instant::now();
                    for sid in sids {
                        st.flush_session(&hub.cfg, &sid, Some(now), &IngestOpts::default());
                    }
                    st.flush_index(&hub.cfg);
                    st.persist_checkpoints(&hub.cfg);
                    let now = Instant::now();
                    st.sessions.values().filter_map(|p| p.next_flush_deadline(now)).min()
                };
                // Deadline-driven: sleep until the next flush is due, or until something wakes
                // us. The idle cap only guards a missed wake.
                let idle = Instant::now() + Duration::from_millis(IDLE_TICK_MS);
                let until = next.map_or(idle, |d| d.max(Instant::now() + Duration::from_millis(1)));
                tokio::select! {
                    _ = WAKE.notified() => {}
                    _ = tokio::time::sleep_until(tokio::time::Instant::from_std(until)) => {}
                }
            }
        });
    }

    fn deliver_post(&self, conn: u64) {
        WAKE.notify_one();
        let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        let items = st.post.remove(&conn).unwrap_or_default();
        for (sid, r) in items {
            st.deliver(&self.cfg, &sid, r, &IngestOpts::default());
        }
        let items = st.index_post.remove(&conn).unwrap_or_default();
        for (ws, r) in items {
            st.deliver_index(&self.cfg, &ws, r);
        }
    }

    /// Accept connections forever. Frames are flushed by an internal 10 ms ticker honoring each
    /// subscription's profile window.
    pub async fn serve(&self, listener: TcpListener) {
        self.start_ticker();
        let mut n = 0u64;
        loop {
            let Ok((stream, peer_addr)) = listener.accept().await else {
                continue;
            };
            let peer = peer_addr.ip().to_string();
            if self.refuse.load(std::sync::atomic::Ordering::SeqCst) {
                drop(stream);
                self.emit(json!({"ev": "refused"}));
                continue;
            }
            n += 1;
            let (hub, conn) = (self.clone(), n);
            tokio::spawn(async move { hub.serve_stream(stream, conn, peer).await });
        }
    }

    async fn serve_stream(&self, mut stream: tokio::net::TcpStream, conn: u64, peer: String) {
        if let Some(d) = &self.cfg.devices {
            if crate::pairing::try_redeem(&mut stream, &self.cfg.server, d).await {
                return;
            }
        }
        if let Some(o) = &self.cfg.http {
            if crate::http_routes::try_serve(&mut stream, &self.cfg.server, o).await {
                return;
            }
        }
        use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
        let cfg2 = self.cfg.server.clone();
        let devices = self.cfg.devices.clone();
        let tier_slot = Arc::new(Mutex::new(Tier::Full));
        let tier_w = tier_slot.clone();
        let cb = move |req: &Request, resp: Response| match check_upgrade_dev(req, &cfg2, devices.as_deref(), &peer) {
            Ok(t) => {
                *tier_w.lock().unwrap_or_else(|e| e.into_inner()) = t;
                Ok(resp)
            }
            Err(code) => {
                let mut r = ErrorResponse::new(None);
                *r.status_mut() = code;
                Err(r)
            }
        };
        let wscfg = tokio_tungstenite::tungstenite::protocol::WebSocketConfig {
            max_message_size: Some(crate::limits::MAX_WS_MESSAGE_BYTES),
            max_frame_size: Some(crate::limits::MAX_WS_MESSAGE_BYTES),
            ..Default::default()
        };
        let Ok(ws) =
            tokio_tungstenite::accept_hdr_async_with_config(stream, cb, Some(wscfg)).await
        else {
            return;
        };
        self.emit(json!({"ev": "conn_open", "conn": conn}));
        let (tx, mut rx) = ConnTx::new(self.cfg.conn_queue_cap_bytes);
        let wtx = tx.clone();
        self.st.lock().unwrap_or_else(|e| e.into_inner()).conns.insert(conn, tx);
        let tier = *tier_slot.lock().unwrap_or_else(|e| e.into_inner());
        let handler = ConnHandler {
            hub: self.clone(),
            conn,
            tier,
        };
        let mut scope = ConnectionScope::new(
            format!("conn-{conn}"),
            ClientMode::WebRemoteReplayable,
            self.cfg.server.host_caps.clone(),
        );
        let ping_every = Duration::from_millis(self.cfg.keepalive_ping_ms);
        let pong_timeout = Duration::from_millis(self.cfg.pong_timeout_ms);
        let mut ping = tokio::time::interval_at(tokio::time::Instant::now() + ping_every, ping_every);
        ping.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        // Write pump on its own task: a send that pends on a stalled client no longer parks the
        // read / keepalive / close handling below.
        let (mut sink, mut stream) = ws.split();
        let pump_tx = wtx.clone();
        let mut writer = tokio::spawn(async move {
            let mut enc: Option<crate::bandwidth::StreamEncoder> = None;
            while let Some((g, out)) = rx.recv().await {
                if !pump_tx.on_dequeue(g, &out) {
                    continue;
                }
                let r = match out {
                    Out::Text(t) | Out::Reply(t) => sink.send(wire_msg(&mut enc, t)).await,
                    Out::Raw(m) => sink.send(m).await,
                    Out::Compress => {
                        enc = Some(crate::bandwidth::StreamEncoder::new(crate::bandwidth::dict_bytes()));
                        Ok(())
                    }
                    Out::Close => {
                        let _ = sink.close().await;
                        return;
                    }
                };
                if r.is_err() {
                    return;
                }
            }
            let _ = sink.close().await;
        });
        let mut compress_on = false;
        // Any inbound frame (data, ping or pong) proves the link is alive.
        let mut last_seen = Instant::now();
        loop {
            tokio::select! {
                _ = ping.tick() => {
                    if last_seen.elapsed() >= pong_timeout {
                        self.emit(json!({"ev": "keepalive_timeout", "conn": conn}));
                        break
                    }
                    let _ = wtx.send(Out::Raw(Ws::Ping(Vec::new())));
                }
                _ = wtx.kill.notified() => break,
                _ = &mut writer => break,
                m = stream.next() => {
                    let Some(Ok(m)) = m else { break };
                    last_seen = Instant::now();
                    match m {
                        Ws::Text(t) => match rpc::parse(&t) {
                            Ok(Message::Request { id, method, params }) => {
                                // A panicking handler must not kill the connection (and, via mutex
                                // poisoning, the whole hub): answer the request with an error and
                                // keep serving. Locks tolerate poison; this is the last line.
                                let out = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                    dispatch(&mut scope, &handler, id, &method, params, now_ms())
                                })) {
                                    Ok(o) => o,
                                    Err(_) => {
                                        self.emit(json!({"ev": "handler_panic", "conn": conn, "method": method}));
                                        Message::error(id, "fault.internal", "handler panicked", None)
                                    }
                                };
                                let _ = wtx.send(Out::Reply(out.to_json()));
                                if !compress_on && self.st.lock().unwrap_or_else(|e| e.into_inner()).bw.get(&conn).map_or(false, |b| b.compress) {
                                    // the negotiate ack went out as text; everything after is a deflate stream
                                    compress_on = true;
                                    let _ = wtx.send(Out::Compress);
                                }
                                // ACK is queued first; only now may this request's frames follow.
                                self.deliver_post(conn);
                            }
                            Ok(_) => {}
                            Err(e) => {
                                let _ = wtx.send(Out::Reply(Message::error(0, "proto.invalidPayload", &e.to_string(), None).to_json()));
                                break
                            }
                        },
                        Ws::Ping(p) => { let _ = wtx.send(Out::Raw(Ws::Pong(p))); }
                        Ws::Close(_) | Ws::Binary(_) => break,
                        _ => {}
                    }
                }
            }
        }
        // Flush what the pump can still send (final error reply, close frame), but never wait on a
        // stalled client: after the grace period the pump is aborted and the socket dropped, so the
        // peer sees a reset instead of a zombie connection.
        let _ = wtx.tx.send((u64::MAX, Out::Close));
        if tokio::time::timeout(Duration::from_millis(CLOSE_GRACE_MS), &mut writer).await.is_err() {
            writer.abort();
            self.emit(json!({"ev": "conn_force_closed", "conn": conn}));
        }
        self.emit(json!({"ev": "conn_close", "conn": conn}));
        self.cfg.services.connection_closed(conn);
        self.uploads.lock().unwrap_or_else(|e| e.into_inner()).drop_connection(conn);
        let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        st.conns.remove(&conn);
        st.subs.remove(&conn);
        st.post.remove(&conn);
        st.index_post.remove(&conn);
        st.bw.remove(&conn);
        for p in st.sessions.values_mut() {
            p.drop_connection(conn);
        }
        let cs = State::index_conn(conn);
        for p in st.index.values_mut() {
            for id in p.subscription_ids() {
                p.unsubscribe(&id, Some(&cs));
            }
        }
    }
}

/// Text frame, or a binary deflate-stream message once compression was negotiated.
fn wire_msg(enc: &mut Option<crate::bandwidth::StreamEncoder>, s: String) -> Ws {
    match enc {
        Some(e) => Ws::Binary(e.encode(s.as_bytes())),
        None => Ws::text(s),
    }
}

fn fault(f: crate::attachments::Fault) -> (String, String) {
    (f.0.to_string(), f.1)
}

impl Hub {
    /// Read-only row-target queries: `fileChanges`, `attachmentRead`, `attachmentStat` (original
    /// `v4-gateway.ts` `fileChanges` / `conversationAttachmentRead` / `conversationAttachmentStat`).
    pub fn read_query(&self, m: &str, p: &Value) -> HResult {
        // Not row-targeted: `turnChanges` asks about a session or one of its turns, so it answers
        // before the row/revision checks the other three queries need.
        if m == "v4/conversation/turnChanges" {
            let (sid, turn) = turn_changes_params(p)?;
            let f = self.cfg.turn_changes.as_ref().ok_or_else(|| err("fault.turnChanges.unsupported", "turn changes unavailable"))?;
            return f(sid, turn);
        }
        let o = p.as_object().ok_or_else(|| invalid("params"))?;
        let sid = o.get("sessionId").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or_else(|| invalid("sessionId"))?;
        let t = o.get("target").and_then(Value::as_object).ok_or_else(|| invalid("target"))?;
        let rid = t.get("rowId").and_then(Value::as_u64).ok_or_else(|| invalid("target.rowId"))?;
        let eid = t.get("entityId").and_then(Value::as_str).ok_or_else(|| invalid("target.entityId"))?;
        let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        st.ensure_session(&self.cfg, sid)?;
        let pubr = &st.sessions[sid];
        let row = pubr
            .snapshot()
            .rows
            .window
            .iter()
            .find(|r| r.row_id == rid && r.entity_id.as_deref() == Some(eid))
            .cloned();
        if m == "v4/conversation/fileChanges" || m == "v4/conversation/fileRewindPreview" {
            let rev = o.get("baseRevision").and_then(Value::as_u64).ok_or_else(|| invalid("baseRevision"))?;
            let epoch = o.get("baseLogEpoch").and_then(Value::as_str).ok_or_else(|| invalid("baseLogEpoch"))?;
            if epoch != pubr.log_epoch() {
                return Err(err("proto.staleLogEpoch", "stale log epoch"));
            }
            if rev != pubr.revision() {
                return Err(err("proto.staleRevision", "stale revision"));
            }
            let row = row.ok_or_else(|| err("proto.targetNotFound", "row target not found"))?;
            drop(st);
            if m == "v4/conversation/fileRewindPreview" {
                let f = self.cfg.file_rewind_preview.as_ref().ok_or_else(|| err("fault.fileRewindPreview.unsupported", "file rewind preview unavailable"))?;
                return f(sid, &row);
            }
            let f = self.cfg.file_changes.as_ref().ok_or_else(|| err("fault.fileChanges.unsupported", "file changes unavailable"))?;
            return f(sid, &row);
        }
        let authz = if m == "v4/conversation/attachmentStat" { "fault.attachment.shareStatNotAuthorized" } else { "fault.attachment.shareReadNotAuthorized" };
        let row = row.filter(|r| r.kind == crate::frame::RowKind::UserInput).ok_or_else(|| err(authz, "not authorized"))?;
        let idx = o.get("attachmentIndex").and_then(Value::as_u64).ok_or_else(|| invalid("attachmentIndex"))? as usize;
        let rf = o.get("ref").and_then(Value::as_str).ok_or_else(|| invalid("ref"))?;
        let att = row
            .rest
            .get("attachments")
            .and_then(Value::as_array)
            .and_then(|a| a.get(idx))
            .filter(|a| a.get("ref").and_then(Value::as_str) == Some(rf) || a.get("previewRef").and_then(Value::as_str) == Some(rf))
            .ok_or_else(|| err(authz, "not authorized"))?;
        let _ = att;
        drop(st);
        let up = self.uploads.lock().unwrap_or_else(|e| e.into_inner());
        let blob = up
            .blob(rf)
            .filter(|b| b.session_id == sid)
            .ok_or_else(|| err("fault.attachment.notFound", "attachment not found"))?;
        let total = blob.bytes.len() as u64;
        if m == "v4/conversation/attachmentStat" {
            return Ok(json!({"mediaType": blob.mime, "totalBytes": total}));
        }
        let off = o.get("offset").and_then(Value::as_u64).ok_or_else(|| invalid("offset"))?;
        let lim = o
            .get("limit")
            .and_then(Value::as_u64)
            .filter(|n| (1..=crate::limits::ATTACHMENT_CHUNK_MAX_BYTES as u64).contains(n))
            .ok_or_else(|| invalid("limit"))?;
        if off > total {
            return Err(err("fault.attachment.previewRangeInvalid", "offset beyond end"));
        }
        let end = (off + lim).min(total);
        use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
        Ok(json!({
            "dataBase64": B64.encode(&blob.bytes[off as usize..end as usize]),
            "mediaType": blob.mime,
            "totalBytes": total,
            "nextOffset": if end < total { json!(end) } else { Value::Null },
        }))
    }

    /// `rowsRange` for in-process callers (the share bridge); same result as the wire query.
    pub fn rows_range_of(&self, sid: &str, before: Option<u64>, limit: usize) -> HResult {
        let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        st.ensure_session(&self.cfg, sid)?;
        Ok(st.sessions[sid].rows_range(before, limit))
    }

    fn emit(&self, v: Value) {
        if let Some(f) = &self.cfg.on_event {
            f(v);
        }
    }

    fn attachment(&self, conn: u64, m: &str, p: Value) -> HResult {
        use crate::attachments::BeginParams;
        let o = p.as_object().ok_or_else(|| invalid("params"))?;
        let s = |k: &str| o.get(k).and_then(Value::as_str).map(str::to_string);
        let req = |k: &str| s(k).filter(|v| !v.is_empty()).ok_or_else(|| invalid(k));
        let u = |k: &str| o.get(k).and_then(Value::as_u64).ok_or_else(|| invalid(k));
        let now = Instant::now();
        let mut up = self.uploads.lock().unwrap_or_else(|e| e.into_inner());
        match m {
            "v4/attachment/begin" => {
                check_keys(
                    o,
                    &[
                        "connectionId",
                        "uploadId",
                        "sessionId",
                        "fileName",
                        "mime",
                        "totalBytes",
                        "totalChunks",
                        "checksum",
                    ],
                )?;
                let bp = BeginParams {
                    upload_id: req("uploadId")?,
                    session_id: req("sessionId")?,
                    file_name: req("fileName")?,
                    mime: req("mime")?,
                    total_bytes: u("totalBytes")?,
                    total_chunks: u("totalChunks")?,
                    checksum: req("checksum")?,
                };
                let chunks = bp.total_chunks;
                let r = up.begin(conn, bp, now).map_err(fault);
                if r.is_ok() {
                    self.emit(json!({"ev": "upload_begin", "chunks": chunks}));
                }
                r
            }
            "v4/attachment/chunk" => {
                check_keys(
                    o,
                    &[
                        "connectionId",
                        "uploadId",
                        "sessionId",
                        "chunkIndex",
                        "dataBase64",
                    ],
                )?;
                let data = o
                    .get("dataBase64")
                    .and_then(Value::as_str)
                    .ok_or_else(|| invalid("dataBase64"))?;
                up.chunk(
                    conn,
                    &req("uploadId")?,
                    &req("sessionId")?,
                    u("chunkIndex")?,
                    data,
                    now,
                )
                .map_err(fault)
            }
            "v4/attachment/commit" => {
                check_keys(o, &["connectionId", "uploadId", "sessionId"])?;
                let uid = req("uploadId")?;
                let meta = up.staged_meta(conn, &uid);
                let r = up.commit(conn, &uid, &req("sessionId")?, now).map_err(fault);
                if let (Ok(_), Some((bytes, sha))) = (&r, meta) {
                    self.emit(json!({"ev": "upload_commit", "bytes": bytes, "sha256": sha}));
                }
                r
            }
            "v4/attachment/status" => {
                check_keys(o, &["connectionId", "uploadId", "sessionId"])?;
                up.status(conn, &req("uploadId")?, &req("sessionId")?).map_err(fault)
            }
            "v4/attachment/abort" => {
                check_keys(o, &["connectionId", "uploadId", "sessionId"])?;
                Ok(up.abort(conn, &req("uploadId")?, &req("sessionId")?))
            }
            _ => Err(err("fault.method.unknown", m)),
        }
    }

    fn search_files(&self, p: Value) -> HResult {
        let o = p.as_object().ok_or_else(|| invalid("params"))?;
        check_keys(
            o,
            &["rootPath", "workspaceIdentity", "query", "limit", "refresh"],
        )?;
        let root = o
            .get("rootPath")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| invalid("rootPath"))?;
        let query = o
            .get("query")
            .and_then(Value::as_str)
            .ok_or_else(|| invalid("query"))?;
        let limit = match o.get("limit") {
            None => crate::fsearch::DISPLAY_CAP,
            Some(v) => v.as_u64().ok_or_else(|| invalid("limit"))? as usize,
        };
        let refresh = match o.get("refresh") {
            None => false,
            Some(v) => v.as_bool().ok_or_else(|| invalid("refresh"))?,
        };
        let ident = match o.get("workspaceIdentity") {
            None => None,
            Some(v) => Some(
                v.as_str()
                    .ok_or_else(|| invalid("workspaceIdentity"))?
                    .trim()
                    .to_string(),
            ),
        };
        let canon = std::fs::canonicalize(root)
            .map_err(|_| err("fault.fs.rootNotAllowed", "root not accessible"))?;
        let dynamic = self.cfg.dyn_allowed_roots.as_ref().map(|f| f()).unwrap_or_default();
        let allowed = self
            .cfg
            .allowed_roots
            .iter()
            .chain(dynamic.iter())
            .filter_map(|r| std::fs::canonicalize(r).ok())
            .any(|r| canon.starts_with(&r));
        if !allowed {
            return Err(err(
                "fault.fs.rootNotAllowed",
                "root is outside the allowed workspace roots",
            ));
        }
        if limit == 0 {
            return Ok(json!({"entries": []}));
        }
        let key = ident
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| root.to_string());
        self.emit(json!({"ev": "search", "refresh": refresh}));
        let mut c = self.fsx.lock().unwrap_or_else(|e| e.into_inner());
        let idx = c.get(&key, &canon, refresh, Instant::now());
        let entries: Vec<Value> = crate::fsearch::search(idx, query, limit)
            .iter()
            .map(|e| e.to_value())
            .collect();
        Ok(json!({"entries": entries}))
    }

    fn workspace_list(&self, p: Value) -> HResult {
        // Params are an empty object; a workspaceIdentity filter may be added later.
        let o = p.as_object().ok_or_else(|| invalid("params"))?;
        check_keys(o, &[])?;
        let workspaces = if self.cfg.workspaces.is_empty() {
            vec![self.default_workspace()]
        } else {
            self.cfg.workspaces.clone()
        };
        let active = self
            .cfg
            .active_workspace
            .as_deref()
            .and_then(|a| {
                workspaces
                    .iter()
                    .find(|w| w.workspace_path == a || workspace_key(w) == a)
            })
            .or_else(|| workspaces.first())
            .map(workspace_key);
        let mut result = Map::new();
        result.insert(
            "workspaces".into(),
            workspaces.iter().map(workspace_value).collect(),
        );
        if let Some(a) = active {
            result.insert("activeWorkspaceKey".into(), Value::String(a));
        }
        Ok(Value::Object(result))
    }

    fn project_list(&self, p: Value) -> HResult {
        let o = p.as_object().ok_or_else(|| invalid("params"))?;
        check_keys(o, &[])?;
        Ok(json!({"projects": self.cfg.projects.iter().map(project_value).collect::<Vec<_>>()}))
    }

    fn default_workspace(&self) -> WorkspaceInfo {
        let root = self
            .cfg
            .allowed_roots
            .first()
            .cloned()
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        WorkspaceInfo {
            workspace_path: root.to_string_lossy().into_owned(),
            workspace_identity: None,
            label: None,
        }
    }
}

struct ConnHandler {
    hub: Hub,
    conn: u64,
    tier: Tier,
}

/// What a `viewer` device may call: handshake, reading and subscribing, and the read-only
/// queries. Everything that mutates (commands, uploads, host services, reev/*) is refused.
pub fn viewer_allows(m: &str) -> bool {
    matches!(
        m,
        "v4/hello"
            | "v4/initialize"
            | "v4/ping"
            | "v4/conversation/subscribe"
            | "v4/conversation/resync"
            | "v4/conversation/unsubscribe"
            | "v4/conversation/rowsRange"
            | "v4/conversation/fileChanges"
            | "v4/conversation/fileRewindPreview"
            | "v4/conversation/turnChanges"
            | "v4/conversation/attachmentRead"
            | "v4/conversation/attachmentStat"
            | "v4/commands/query"
            | "host/_methods"
            | "host/_subscribe"
            | "host/_unsubscribe"
            | "reev/blob/range"
            | "reev/bandwidth/negotiate"
    )
}

impl Handler for ConnHandler {
    fn handle(&self, scope: &mut ConnectionScope, m: &str, p: Value) -> HResult {
        if self.tier == Tier::Viewer && !viewer_allows(m) {
            return Err(err("auth.forbidden", "viewer devices are read-only"));
        }
        let hub = &self.hub;
        let cfg = &hub.cfg;
        let legacy = cfg.legacy_client_shapes;
        let ev = match m {
            method::SUBSCRIBE => "subscribe",
            method::RESYNC => "resync",
            method::UNSUBSCRIBE => "unsubscribe",
            method::COMMAND => "command",
            _ => "",
        };
        if !ev.is_empty() {
            hub.emit(
                json!({"ev": ev, "base": p.get("base").cloned().unwrap_or(Value::Null),
                "force": p.get("forceSnapshot").and_then(Value::as_bool).unwrap_or(false),
                "topic": p.get("topic").cloned().unwrap_or(Value::Null)}),
            );
        }
        if matches!(
            m,
            "v4/conversation/fileChanges"
                | "v4/conversation/fileRewindPreview"
                | "v4/conversation/turnChanges"
                | "v4/conversation/attachmentRead"
                | "v4/conversation/attachmentStat"
                | "v4/attachment/read"
        ) {
            if let Err(f) = scope.require_ready() {
                return Err(err(f.0, "handshake required"));
            }
            return hub.read_query(m, &p);
        }
        if m.starts_with("v4/attachment/") {
            return hub.attachment(self.conn, m, p);
        }
        if m == "host/_subscribe" || m == "host/_unsubscribe" {
            let chans: Vec<String> = p
                .get("channels")
                .and_then(Value::as_array)
                .ok_or_else(|| invalid("channels"))?
                .iter()
                .map(|c| c.as_str().map(String::from).ok_or_else(|| invalid("channels")))
                .collect::<Result<_, _>>()?;
            let mut st = hub.st.lock().unwrap_or_else(|e| e.into_inner());
            let set = st.subs.entry(self.conn).or_default();
            for c in chans {
                if m == "host/_subscribe" {
                    set.insert(c);
                } else {
                    set.remove(&c);
                }
            }
            return Ok(json!({"channels": set.iter().cloned().collect::<Vec<_>>()}));
        }
        // Mutating automation calls from a WS client are the authenticated user's: the hub stamps the
        // source itself and ignores whatever the client sent. Agent-originated calls never come in
        // through here and are refused by the scheduler (approval required).
        let mut p = p;
        if matches!(m, "host/scheduler/save" | "host/scheduler/delete" | "host/scheduler/setEnabled" | "host/subagent-runs/stop" | "host/subagent-runs/compact" | "host/subagent-runs/handoff" | "host/subagent-runs/policySet" | "host/subagent-runs/thresholdSet") {
            if let Some(o) = p.as_object_mut() {
                o.insert("source".into(), json!("user"));
            }
        }
        if let Some(r) = crate::services::with_conn(self.conn, || cfg.services.dispatch(m, p.clone())) {
            return r;
        }
        if m == BANDWIDTH_NEGOTIATE || m == BLOB_RANGE {
            if let Err(f) = scope.require_ready() {
                return Err(err(f.0, "handshake required"));
            }
            let mut st = hub.st.lock().unwrap_or_else(|e| e.into_inner());
            if m == BLOB_RANGE {
                let id = p.get("id").and_then(Value::as_str).ok_or_else(|| invalid("id"))?;
                let off = p.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
                let len = p.get("length").and_then(Value::as_u64).ok_or_else(|| invalid("length"))?.min(crate::limits::MAX_WS_MESSAGE_BYTES as u64 / 2) as usize;
                return match st.blobs.range(id, off, len) {
                    Some((text, total)) => Ok(json!({"id": id, "offset": off, "text": text, "totalBytes": total})),
                    None => Err(err("fault.blob.notFound", "blob not found or evicted")),
                };
            }
            // opt-in parse + clamp lives in bandwidth::negotiate (property-tested)
            let bw = crate::bandwidth::negotiate(&p);
            let lazy = bw.lazy;
            let compress = bw.compress;
            st.bw.insert(self.conn, bw);
            return Ok(json!({"lazyRows": lazy, "compression": if compress { json!("deflate-stream") } else { Value::Null },
                "maxInline": bw.max_inline, "preview": bw.preview, "rangeMethod": BLOB_RANGE}));
        }
        if m == SEARCH_FILES {
            return hub.search_files(p);
        }
        if m == WORKSPACE_LIST {
            return hub.workspace_list(p);
        }
        if m == PROJECT_LIST {
            return hub.project_list(p);
        }
        let mut st = hub.st.lock().unwrap_or_else(|e| e.into_inner());
        match m {
            method::SUBSCRIBE => {
                let o = p.as_object().ok_or_else(|| invalid("params"))?;
                let mut allowed = vec![
                    "topic",
                    "base",
                    "retryInitialization",
                    "visibility",
                    "additionalDirectories",
                    "workspace",
                    "legacyTaskIds",
                    "resumeThoughtLevel",
                    "initialTailRows",
                ];
                if legacy {
                    allowed.push("forceSnapshot");
                }
                check_keys(o, &allowed)?;
                let topic = o
                    .get("topic")
                    .and_then(Value::as_str)
                    .ok_or_else(|| invalid("topic"))?;
                let sid = match parse_topic(topic)? {
                    Topic::Conversation(s) => s.to_string(),
                    Topic::SessionsIndex(ws) => {
                        let base = match o.get("base") {
                            None => None,
                            Some(b) => Some(parse_base(b)?),
                        };
                        st.ensure_index(cfg, ws)?;
                        let conn = State::index_conn(self.conn);
                        let b = base.map(|b| reev_index::Base { log_epoch: b.log_epoch, seq: b.seq });
                        let p = st.index.get_mut(ws).unwrap();
                        let out = p.subscribe_reserved(&conn, b.as_ref());
                        let mode = match out.mode {
                            reev_index::SubscribeMode::Snapshot => "snapshot",
                            reev_index::SubscribeMode::Resume => "resume",
                        };
                        let ack = json!({"subscriptionId": out.subscription_id, "mode": mode, "logEpoch": p.log_epoch});
                        scope.replace_subscription(topic, &out.subscription_id);
                        if let Some(r) = out.reservation {
                            st.index_post.entry(self.conn).or_default().push((ws.to_string(), r));
                        }
                        return Ok(if legacy {
                            json!({"subscriptionId": ack["subscriptionId"], "logEpoch": ack["logEpoch"], "mode": mode, "ack": ack})
                        } else {
                            json!({"ack": ack})
                        });
                    }
                };
                let mut base = match o.get("base") {
                    None => None,
                    Some(b) => Some(parse_base(b)?),
                };
                if legacy && o.get("forceSnapshot").and_then(Value::as_bool) == Some(true) {
                    base = None;
                }
                let tail = match o.get("initialTailRows") {
                    None => None,
                    Some(v) => {
                        let n = v
                            .as_u64()
                            .filter(|n| (1..=60).contains(n))
                            .ok_or_else(|| invalid("initialTailRows"))?;
                        Some(n as usize)
                    }
                };
                st.ensure_session(cfg, &sid)?;
                let out = st.sessions.get_mut(&sid).unwrap().subscribe(
                    self.conn,
                    base,
                    cfg.profile,
                    tail,
                );
                scope.replace_subscription(topic, &out.ack.subscription_id);
                if let Some(r) = out.reservation {
                    st.post.entry(self.conn).or_default().push((sid, r));
                }
                Ok(if legacy {
                    json!({"subscriptionId": out.ack.subscription_id, "logEpoch": out.ack.log_epoch, "mode": out.ack.mode.as_str(), "ack": out.ack.to_value()})
                } else {
                    json!({"ack": out.ack.to_value()})
                })
            }
            method::RESYNC => {
                let o = p.as_object().ok_or_else(|| invalid("params"))?;
                check_keys(o, &["subscriptionId", "base", "forceSnapshot"])?;
                let sub = o
                    .get("subscriptionId")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty() && s.len() <= 1024)
                    .ok_or_else(|| invalid("subscriptionId"))?;
                let base = match o.get("base") {
                    Some(Value::Null) => None,
                    Some(b) => Some(parse_base(b)?),
                    None if legacy => None,
                    None => return Err(invalid("base is required (null allowed)")),
                };
                let force = match o.get("forceSnapshot") {
                    None => false,
                    Some(v) => v.as_bool().ok_or_else(|| invalid("forceSnapshot"))?,
                };
                let conn_s = State::index_conn(self.conn);
                if let Some(ws) = st
                    .index
                    .iter()
                    .find(|(_, pb)| pb.has_subscription(sub, Some(&conn_s)))
                    .map(|(k, _)| k.clone())
                {
                    let b = base.map(|b| reev_index::Base { log_epoch: b.log_epoch, seq: b.seq });
                    let p = st.index.get_mut(&ws).unwrap();
                    let out = p
                        .resync_reserved(sub, b.as_ref(), force)
                        .ok_or_else(|| err("fault.subscription.notOwned", "subscription not owned"))?;
                    let mode = match out.mode {
                        reev_index::SubscribeMode::Snapshot => "snapshot",
                        reev_index::SubscribeMode::Resume => "resume",
                    };
                    let ack = json!({"subscriptionId": sub, "mode": mode, "logEpoch": p.log_epoch});
                    if let Some(r) = out.reservation {
                        st.index_post.entry(self.conn).or_default().push((ws, r));
                    }
                    return Ok(if legacy { json!({"ok": true, "mode": mode, "ack": ack}) } else { json!({"ack": ack}) });
                }
                let sid = st
                    .sessions
                    .iter()
                    .find(|(_, pb)| pb.has_subscription(sub, self.conn))
                    .map(|(k, _)| k.clone())
                    .ok_or_else(|| err("fault.subscription.notOwned", "subscription not owned"))?;
                let out = st
                    .sessions
                    .get_mut(&sid)
                    .unwrap()
                    .resync(sub, self.conn, base, force)
                    .map_err(|_| err("fault.subscription.notOwned", "subscription not owned"))?;
                if let Some(r) = out.reservation {
                    st.post.entry(self.conn).or_default().push((sid, r));
                }
                Ok(if legacy {
                    json!({"ok": true, "mode": out.ack.mode.as_str(), "ack": out.ack.to_value()})
                } else {
                    json!({"ack": out.ack.to_value()})
                })
            }
            method::UNSUBSCRIBE => {
                let o = p.as_object().ok_or_else(|| invalid("params"))?;
                check_keys(o, &["topic", "subscriptionId"])?;
                let sub = o
                    .get("subscriptionId")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| invalid("subscriptionId"))?;
                let topic = o.get("topic").and_then(Value::as_str);
                if topic.is_none() && !legacy {
                    return Err(invalid("topic"));
                }
                let conn_s = State::index_conn(self.conn);
                let idx: Vec<String> = st
                    .index
                    .iter()
                    .filter(|(_, pb)| pb.has_subscription(sub, Some(&conn_s)))
                    .map(|(k, _)| k.clone())
                    .collect();
                for ws in idx {
                    st.index.get_mut(&ws).unwrap().unsubscribe(sub, Some(&conn_s));
                    scope.disown(&reev_index::sessions_index_topic(&ws), sub);
                }
                let found: Vec<String> = st
                    .sessions
                    .iter()
                    .filter(|(_, pb)| pb.has_subscription(sub, self.conn))
                    .map(|(k, _)| k.clone())
                    .collect();
                for sid in found {
                    st.sessions
                        .get_mut(&sid)
                        .unwrap()
                        .unsubscribe(sub, self.conn);
                    scope.disown(&format!("conversation/{sid}"), sub);
                }
                Ok(if legacy {
                    json!({"ok": true})
                } else {
                    json!({})
                })
            }
            method::ROWS_RANGE => {
                let o = p.as_object().ok_or_else(|| invalid("params"))?;
                let mut allowed = vec!["sessionId", "beforeRowId", "limit"];
                if legacy {
                    allowed.extend(["topic", "before"]);
                }
                check_keys(o, &allowed)?;
                let sid = match (
                    o.get("sessionId").and_then(Value::as_str),
                    o.get("topic").and_then(Value::as_str),
                ) {
                    (Some(s), _) if !s.is_empty() => s.to_string(),
                    (_, Some(t)) if legacy => session_of_topic(t)?.to_string(),
                    _ => return Err(invalid("sessionId")),
                };
                let before =
                    match o
                        .get("beforeRowId")
                        .or(if legacy { o.get("before") } else { None })
                    {
                        None => None,
                        Some(v) => Some(v.as_u64().ok_or_else(|| invalid("beforeRowId"))?),
                    };
                let limit = match o.get("limit") {
                    None if legacy => 60,
                    Some(v) => v
                        .as_u64()
                        .filter(|n| (1..=crate::limits::ROWS_RANGE_MAX_LIMIT as u64).contains(n))
                        .ok_or_else(|| invalid("limit"))? as usize,
                    None => return Err(invalid("limit")),
                };
                st.ensure_session(cfg, &sid)?;
                let mut out = st.sessions[&sid].rows_range(before, limit);
                if let Some(bw) = st.bw.get(&self.conn).copied().filter(|b| b.lazy) {
                    elide_value(&mut out, &bw, &mut st.blobs);
                }
                Ok(out)
            }
            method::COMMAND => {
                let raw = match (&p, legacy) {
                    (Value::Object(o), true) if o.len() == 1 && o.contains_key("envelope") => {
                        o["envelope"].clone()
                    }
                    _ => p.clone(),
                };
                if !raw.is_object() {
                    return Err(invalid("params"));
                }
                // v4 attachment refs: committed upload refs become files on disk (REEV_ATTACH_DIR/files) the
                // engine hands to the model as `[Attachment: <path>]`. sendText carries them at
                // /payload/attachments, createSession at /payload/firstInput/attachments. sendText keeps the
                // original's drop of an unknown ref; createSession rejects, because a first input that lost
                // its file silently is a turn the user cannot see was wrong.
                let mut raw = raw;
                let create = raw.get("type").and_then(Value::as_str) == Some("createSession");
                let dir = std::env::var_os("REEV_ATTACH_DIR").map(std::path::PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("reev-attach"));
                let missing = {
                    let up = hub.uploads.lock().unwrap_or_else(|e| e.into_inner());
                    crate::attachments::materialize_command_refs(&mut raw, &up, &dir)
                };
                if create && !missing.is_empty() {
                    log::info!(target: "REEV", "REEV_V4_ATTACH reject cmd=createSession missing={}", missing.len()); // logcat marker
                    return Err(invalid(&format!("attachment ref not found: {}", missing[0])));
                }
                if let Some(cid) = raw.get("clientId").and_then(Value::as_str) {
                    scope
                        .check_command_client(cid)
                        .map_err(|f| err(f.0, "client mismatch"))?;
                }
                hub.run_command_locked(&mut st, raw)
            }
            method::COMMANDS_QUERY => {
                let o = p.as_object().ok_or_else(|| invalid("params"))?;
                check_keys(o, &["commands", "clock"])?;
                let cmds = o
                    .get("commands")
                    .and_then(Value::as_array)
                    .filter(|a| (1..=64).contains(&a.len()))
                    .ok_or_else(|| invalid("commands"))?;
                let mut results = vec![];
                for k in cmds {
                    let ko = k.as_object().ok_or_else(|| invalid("key"))?;
                    check_keys(ko, &["sessionId", "commandId"])?;
                    let cid = ko
                        .get("commandId")
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty())
                        .ok_or_else(|| invalid("commandId"))?;
                    let sid = match ko.get("sessionId") {
                        Some(Value::Null) => None,
                        Some(Value::String(s)) => Some(s.clone()),
                        _ => return Err(invalid("sessionId")),
                    };
                    let r = match st.inbox.query(&sid, cid) {
                        Some(a) => serde_json::to_value(a).unwrap(),
                        None => json!("unknown"),
                    };
                    results.push(json!({"key": k, "result": r}));
                }
                Ok(json!({"results": results}))
            }
            _ => Err(err("fault.method.unknown", m)),
        }
    }
}

#[cfg(test)]
mod conn_queue_tests {
    use super::*;

    fn drain(rx: &mut tokio::sync::mpsc::UnboundedReceiver<(u64, Out)>, c: &ConnTx) -> Vec<String> {
        let mut v = vec![];
        while let Ok((g, o)) = rx.try_recv() {
            if c.on_dequeue(g, &o) {
                if let Out::Text(t) = o {
                    v.push(t);
                }
            }
        }
        v
    }

    #[test]
    fn stalled_client_is_resynced_then_closed_instead_of_growing_unbounded() {
        let (c, mut rx) = ConnTx::new(1000);
        let big = "x".repeat(400);
        assert!(matches!(c.frames(vec![big.clone(), big.clone()], true), FrameSend::Sent));
        assert_eq!(c.queued_bytes(), 800);
        // client never reads: next frame overflows, stale queue dropped, resync requested
        assert!(matches!(c.frames(vec![big.clone()], true), FrameSend::Resync));
        assert_eq!(c.queued_bytes(), 0);
        // the snapshot goes out clean, stale frames are skipped by the writer
        assert!(matches!(c.frames(vec!["snap".into()], true), FrameSend::Sent));
        assert_eq!(drain(&mut rx, &c), vec!["snap".to_string()]);
    }

    #[test]
    fn second_overflow_without_draining_closes_the_connection() {
        let (c, mut rx) = ConnTx::new(1000);
        let big = "y".repeat(600);
        assert!(matches!(c.frames(vec![big.clone()], true), FrameSend::Sent));
        assert!(matches!(c.frames(vec![big.clone()], true), FrameSend::Resync));
        assert!(matches!(c.frames(vec![big.clone()], true), FrameSend::Sent)); // snapshot
        assert!(matches!(c.frames(vec![big.clone()], true), FrameSend::Close));
        let mut saw_close = false;
        while let Ok((_, o)) = rx.try_recv() {
            saw_close |= matches!(o, Out::Close);
        }
        assert!(saw_close);
    }

    #[test]
    fn draining_below_half_cap_clears_the_strike_and_events_drop_when_full() {
        let (c, mut rx) = ConnTx::new(1000);
        let big = "z".repeat(600);
        c.frames(vec![big.clone()], true);
        assert!(matches!(c.frames(vec![big.clone()], true), FrameSend::Resync));
        c.frames(vec![big.clone()], true);
        assert_eq!(drain(&mut rx, &c).len(), 1);
        // reader caught up: a later overflow resyncs again rather than closing
        c.frames(vec![big.clone()], true);
        assert!(matches!(c.frames(vec![big.clone()], true), FrameSend::Resync));
        // lossy host events are dropped while over the cap, not queued
        c.frames(vec![big.clone()], true);
        let before = c.queued_bytes();
        let _ = c.send(Out::Text(big));
        assert_eq!(c.queued_bytes(), before);
    }
}

#[cfg(test)]
mod checkpoint_tests {
    use super::*;

    /// A checkpoint that lands is a temp write plus a rename, so a reader never sees half a file.
    #[test]
    fn a_checkpoint_is_written_atomically_and_a_second_one_replaces_it() {
        let dir = std::env::temp_dir().join(format!("reev-chk-ok-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        write_checkpoint(&dir, "s1", r#"{"seq":1}"#).expect("first write");
        let p = chk_path(&dir, "s1");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), r#"{"seq":1}"#);
        write_checkpoint(&dir, "s1", r#"{"seq":2}"#).expect("replace");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), r#"{"seq":2}"#);
        assert!(!p.with_extension("tmp").exists(), "no temp file is left behind");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// And a checkpoint that cannot be written comes back as an error instead of vanishing: the caller
    /// logs it, which is the difference between "resume may fall back to a snapshot" and a silent lie.
    #[test]
    fn an_unwritable_checkpoint_directory_is_an_error_not_a_no_op() {
        let base = std::env::temp_dir().join(format!("reev-chk-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        // a regular file where the checkpoint directory should be: create_dir_all cannot succeed
        let blocked = base.join("not-a-dir");
        std::fs::write(&blocked, b"x").unwrap();
        let err = write_checkpoint(&blocked, "s1", "{}").expect_err("must fail");
        assert!(matches!(err.kind(), std::io::ErrorKind::AlreadyExists | std::io::ErrorKind::NotADirectory | std::io::ErrorKind::Other), "{err:?}");
        let _ = std::fs::remove_dir_all(&base);
    }
}

#[cfg(test)]
mod change_summary_tests {
    use super::*;

    fn cfg_with(root: &std::path::Path) -> HubConfig {
        let server = ServerConfig {
            token: Arc::new("t".into()),
            allowed_origins: vec![],
            allow_missing_origin: true,
            allowed_hosts: vec![],
            host_caps: crate::handshake::HelloMessage::mobile_default_capabilities(),
            auth_rate: None,
        };
        HubConfig::new(server).with_paths(Arc::new(HubPaths::new(root.join("agent").join("sessions"), root.join("snapshots"), root.join("attachments"))))
    }

    #[test]
    fn the_hub_reads_the_summary_the_recorder_persisted() {
        let root = std::env::temp_dir().join(format!(
            "hubchg-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        let dir = root.join("agent").join("sessions").join("s1");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(reev_agent_core::filechanges::CHANGES_FILE),
            br#"{"fileCount":2,"added":7,"removed":3,"overCap":[{"path":"big.bin","size":10485761}]}"#,
        )
        .unwrap();

        let got = read_change_summary(&cfg_with(&root), "s1").expect("summary read from the sessions root");
        assert_eq!((got.file_count, got.added, got.removed), (2, 7, 3));
        assert_eq!(got.over_cap[0]["size"], serde_json::json!(10485761u64));

        // A session that recorded nothing reads as absent, not as a zero summary.
        assert!(read_change_summary(&cfg_with(&root), "s2").is_none());
        // And a hub built without paths never claims one.
        let bare = HubConfig::new(ServerConfig {
            token: Arc::new("t".into()),
            allowed_origins: vec![],
            allow_missing_origin: true,
            allowed_hosts: vec![],
            host_caps: crate::handshake::HelloMessage::mobile_default_capabilities(),
            auth_rate: None,
        });
        assert!(read_change_summary(&bare, "s1").is_none());
    }
}

#[cfg(test)]
mod parent_session_tests {
    use super::parent_session_of;
    use serde_json::json;

    /// The engine's readSession carries the parent; a child row without it would be a root in the sidebar.
    #[test]
    fn the_parent_link_comes_from_the_session_read() {
        assert_eq!(
            parent_session_of(&json!({"session": {"parentSessionId": "ses_parent"}})).as_deref(),
            Some("ses_parent")
        );
        // absent and empty are the same answer: no parent
        assert_eq!(parent_session_of(&json!({"session": {}})), None);
        assert_eq!(parent_session_of(&json!({"session": {"parentSessionId": ""}})), None);
        assert_eq!(parent_session_of(&json!(null)), None);
    }
}

#[cfg(test)]
mod turn_changes_params_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn no_turn_asks_the_session_question_and_a_named_turn_asks_about_that_turn() {
        assert_eq!(turn_changes_params(&json!({"sessionId": "s1"})).unwrap(), ("s1", None));
        assert_eq!(turn_changes_params(&json!({"sessionId": "s1", "turnId": null})).unwrap(), ("s1", None));
        assert_eq!(turn_changes_params(&json!({"sessionId": "s1", "turnId": " t7 "})).unwrap(), ("s1", Some("t7")));
    }

    #[test]
    fn a_turn_id_that_names_nothing_is_refused_rather_than_answered_with_the_session_totals() {
        // What this breaks to fail: a client that lost its turn id being handed the session summary
        // as if it were that turn's changes. An empty or non-string id is neither question.
        assert_eq!(turn_changes_params(&json!({"sessionId": "s1", "turnId": ""})).unwrap_err().0, "proto.invalidPayload");
        assert_eq!(turn_changes_params(&json!({"sessionId": "s1", "turnId": "   "})).unwrap_err().0, "proto.invalidPayload");
        assert_eq!(turn_changes_params(&json!({"sessionId": "s1", "turnId": 7})).unwrap_err().0, "proto.invalidPayload");
        assert_eq!(turn_changes_params(&json!({"turnId": "t1"})).unwrap_err().0, "proto.invalidPayload");
        assert_eq!(turn_changes_params(&json!({"sessionId": "", "turnId": "t1"})).unwrap_err().0, "proto.invalidPayload");
    }
}

#[cfg(test)]
mod pending_fact_tests {
    use super::*;
    use serde_json::json;

    // Shaped like the v4 snapshot the bridge writes: the same array hub.rs reads, not a PendingFact built by
    // hand - a hand-built fact would pass while the field is still dropped on the real path.
    fn v4_state(items: Value) -> Map<String, Value> {
        json!({ "pendingInteractions": items }).as_object().unwrap().clone()
    }

    #[test]
    fn the_index_fact_carries_the_clock_out_of_the_v4_array() {
        let state = v4_state(json!([{
            "interactionId": "i-1",
            "kind": "permission",
            "payload": { "toolName": "Bash" },
            "autoResolution": { "state": "visibleCountdown", "startedAt": 1_000.0, "visibleAt": 4_000.0, "deadlineAt": 94_000.0 }
        }]));
        let facts = pending_facts(&state);
        assert_eq!(facts.len(), 1);
        let clock = facts[0].auto_resolution.as_ref().expect("the clock the bridge wrote reached the index");
        let wire = serde_json::to_value(clock).unwrap();
        assert_eq!(wire["state"], "visibleCountdown");
        assert_eq!(wire["deadlineAt"], 94_000.0);
        assert_eq!(wire["startedAt"], 1_000.0);
        assert_eq!(wire["visibleAt"], 4_000.0);
    }

    #[test]
    fn a_snoozed_clock_keeps_its_own_two_times() {
        let state = v4_state(json!([{
            "interactionId": "i-2",
            "kind": "userInput",
            "payload": { "toolName": "AskUser" },
            "autoResolution": { "state": "snoozed", "startedAt": 1_000.0, "snoozedAt": 9_000.0 }
        }]));
        let wire = serde_json::to_value(pending_facts(&state)[0].auto_resolution.as_ref().unwrap()).unwrap();
        assert_eq!(wire["state"], "snoozed");
        assert_eq!(wire["snoozedAt"], 9_000.0);
        assert!(wire.get("deadlineAt").is_none());
    }

    #[test]
    fn the_clock_event_refreshes_the_index_row() {
        // Arriving once is not the claim; arriving again when the clock moves is. The index is gated by type,
        // so the event that carries a phase change has to be in the gate or the badge freezes.
        assert!(refreshes_index_on("userInput.autoResolution"));
        assert!(refreshes_index_on("userInput.requested"));
        assert!(refreshes_index_on("userInput.resolved"));
        assert!(!refreshes_index_on("tool.updated"), "the gate is a list, not a pass-through");
    }

    #[test]
    fn an_item_without_a_clock_leaves_the_key_absent() {
        for item in [
            json!({ "interactionId": "i-3", "kind": "permission", "payload": { "toolName": "Bash" } }),
            json!({ "interactionId": "i-3", "kind": "permission", "payload": { "toolName": "Bash" }, "autoResolution": null }),
        ] {
            let facts = pending_facts(&v4_state(json!([item])));
            assert_eq!(facts.len(), 1);
            assert!(facts[0].auto_resolution.is_none(), "no clock in, no clock out");
            let head = reev_index::PendingInteractionHead {
                interaction_id: facts[0].interaction_id.clone(),
                kind: reev_index::InteractionKind::Permission,
                tool_name: facts[0].tool_name.clone(),
                auto_resolution: facts[0].auto_resolution.clone(),
            };
            let wire = serde_json::to_value(&head).unwrap();
            assert!(wire.get("autoResolution").is_none(), "the key is left out, not written as an empty map: {wire}");
        }
    }
}
