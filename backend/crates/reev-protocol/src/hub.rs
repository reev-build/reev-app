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
use crate::ws::{check_upgrade, dispatch, Handler, ServerConfig};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::net::TcpListener;
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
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
}

impl HubConfig {
    /// Route v4 `sendText` / `stop` / `compact` / `resolveInteraction` to the engine behind
    /// `self.services` (call after `services` is set).
    pub fn with_engine_executor(mut self) -> Self {
        self.executor = Arc::new(crate::engine_executor::EngineExecutor { services: self.services.clone() });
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
            http: None,
            workspaces: vec![],
            projects: vec![],
            active_workspace: None,
            sequential_epochs: false,
            on_event: None,
            services: crate::services::ServiceRegistry::with_defaults(),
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
    Text(String),
    Close,
}

struct State {
    sessions: HashMap<String, ConversationPublisher>,
    conns: HashMap<u64, UnboundedSender<Out>>,
    subs: HashMap<u64, std::collections::HashSet<String>>,
    post: HashMap<u64, Vec<(String, Reservation)>>,
    index: HashMap<String, reev_index::SessionsIndexPublisher>,
    index_post: HashMap<u64, Vec<(String, reev_index::Reservation)>>,
    /// session id -> workspace id (learned from the engine), for index upserts
    session_ws: HashMap<String, String>,
    inbox: CommandInbox,
    epoch_n: u64,
    withhold: bool,
    refuse: bool,
}

#[derive(Clone)]
pub struct Hub {
    st: Arc<Mutex<State>>,
    uploads: Arc<Mutex<crate::attachments::UploadStore>>,
    fsx: Arc<Mutex<crate::fsearch::IndexCache>>,
    cfg: Arc<HubConfig>,
}

/// REEV-specific (not a v4 method in the original): host fileService.searchWorkspaceFiles.
pub const SEARCH_FILES: &str = "reev/workspace/searchFiles";
/// REEV-specific (not v4 methods in the original): workspace/project inventory RPCs.
/// `reev/workspace/list {}` -> `{workspaces:[{workspacePath, workspaceIdentity?, label, kind, connectionState?}], activeWorkspaceKey?}`
/// `reev/project/list {}`   -> `{projects:[{id, hostId, name, roots:[{rootPath,position,isPrimary}], pinned}]}`
pub const WORKSPACE_LIST: &str = "reev/workspace/list";
pub const PROJECT_LIST: &str = "reev/project/list";

/// Ingest bridge output for `sid` (creating an empty projection if the provider has none).
fn feed(
    st: &Arc<Mutex<State>>,
    cfg: &Arc<HubConfig>,
    sid: &str,
    f: impl FnOnce(u64, Option<&str>) -> Option<Vec<Vec<Delta>>>,
) {
    let mut g = st.lock().unwrap();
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

/// Derive the sessions-index summary of `sid` from its conversation projection and publish it.
/// `read` is the engine's readSession result (workspace key, created time), `Null` when unavailable.
fn index_sync(st: &Arc<Mutex<State>>, cfg: &Arc<HubConfig>, sid: &str, read: &Value) {
    use reev_index::{ConversationFacts, PendingFact, PendingKind, SessionPhase, SummaryExtra, TitleSource};
    let mut g = st.lock().unwrap();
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
                _ => return,
            }
        }
    };
    if g.ensure_index(cfg, &ws).is_err() {
        return;
    }
    let Some(p) = g.sessions.get(sid) else { return };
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
    let pending: Vec<PendingFact> = state["pendingInteractions"].as_array().map(|a| a.iter().filter_map(|i| {
        Some(PendingFact {
            interaction_id: i["interactionId"].as_str()?.to_string(),
            kind: if i["kind"] == "userInput" { PendingKind::UserInput } else { PendingKind::Permission },
            tool_name: i["payload"]["toolName"].as_str().map(str::to_string),
            has_payload: true,
            auto_resolution: None,
        })
    }).collect()).unwrap_or_default();
    let has_bg = state["backgroundWorks"].as_array().map_or(false, |a| a.iter().any(|w| w["status"] == "running"));
    let last_text = p.rows().iter().rev().find_map(|r| {
        (r.kind == crate::frame::RowKind::AssistantText)
            .then(|| r.rest.get("text").and_then(Value::as_str).filter(|t| !t.trim().is_empty()).map(str::to_string))
            .flatten()
    });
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
        last_assistant_text: last_text,
    };
    let now = now_ms() as i64;
    let created = read["session"]["createdAt"].as_i64().or_else(|| read["session"]["time"]["created"].as_i64()).unwrap_or(now);
    let mut extra = SummaryExtra::new(created, now);
    extra.last_outcome = match phase {
        SessionPhase::CompletedSuccess => Some(reev_index::LastOutcome::Completed),
        SessionPhase::CompletedInterrupted => Some(reev_index::LastOutcome::Interrupted),
        SessionPhase::Error => Some(reev_index::LastOutcome::Error),
        _ => None,
    };
    if g.index.get_mut(&ws).unwrap().ingest_conversation(&facts, &extra) {
        g.flush_index(cfg);
    }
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
        self.sessions.insert(
            sid.into(),
            ConversationPublisher::new(seed, epoch, cfg.publisher.clone()),
        );
        Ok(())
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
        for w in wires.iter() {
            let _ = tx.send(Out::Text(
                json!({"event": rpc::event::FRAME, "payload": w.to_value()}).to_string(),
            ));
        }
        p.commit(&r);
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
        for (i, w) in wires.iter().enumerate() {
            let mut v = w.to_value();
            if o.tamper == Some(Tamper::Corrupt) && i == 0 && v["kind"] == "fragment" {
                let d = v["dataBase64"].as_str().unwrap_or("").to_string();
                let flip = if d.starts_with('A') { "B" } else { "A" };
                v["dataBase64"] = json!(format!("{flip}{}", d.get(1..).unwrap_or("")));
            }
            let _ = tx.send(Out::Text(
                json!({"event": rpc::event::FRAME, "payload": v}).to_string(),
            ));
        }
        p.commit(&r);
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
        let now = Instant::now();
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
        let bridge = Arc::new(crate::v4_bridge::V4Bridge::new());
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
                withhold: false,
                refuse: false,
            })),
            uploads: Arc::default(),
            fsx: Arc::default(),
            cfg: cfg.clone(),
        };
        let st = hub.st.clone();
        hub.cfg.services.set_event_sink(Arc::new(move |channel, event, data| {
            // Engine events also feed the v4 conversation publisher.
            if channel == "zcode-session" {
                let sid = data["sessionId"].as_str().unwrap_or("").to_string();
                if event == "event" && data["event"]["type"] == "session.event" && !sid.is_empty() {
                    let ev = &data["event"]["event"];
                    let d = json!({"sessionId": sid, "event": ev});
                    feed(&st, &cfg, &sid, |next, last| bridge.map(&d, next, last).map(|x| x.1));
                    // background jobs live in the engine projection: refresh after tool results / turn end
                    let ty = ev["type"].as_str().unwrap_or("");
                    let index_ty = matches!(ty, "session.titleUpdated" | "permission.requested" | "permission.resolved" | "userInput.requested" | "userInput.resolved");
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
                    feed(&st, &cfg, &sid, |next, _| bridge.map_fact(&sid, &data["fact"], next));
                }
            }
            let text = rpc::Message::Event {
                event: crate::services::HOST_EVENT.into(),
                payload: json!({"channel": channel, "event": event, "data": data}),
            }
            .to_json();
            let st = st.lock().unwrap();
            for (conn, tx) in st.conns.iter() {
                if st.subs.get(conn).map_or(false, |s| s.contains(channel)) {
                    let _ = tx.send(Out::Text(text.clone()));
                }
            }
        }));
        hub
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
        let mut st = self.st.lock().unwrap();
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
        let mut st = self.st.lock().unwrap();
        st.ensure_index(&self.cfg, workspace_id)?;
        let r = f(st.index.get_mut(workspace_id).unwrap());
        st.flush_index(&self.cfg);
        Ok(r)
    }

    /// Test/read access to a workspace's index publisher.
    pub fn with_index<R>(&self, workspace_id: &str, f: impl FnOnce(&reev_index::SessionsIndexPublisher) -> R) -> Option<R> {
        self.st.lock().unwrap().index.get(workspace_id).map(f)
    }

    /// New projection and epoch for a session (server restart / rehydrate).
    pub fn bump_epoch(&self, sid: &str) {
        let mut st = self.st.lock().unwrap();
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
        for tx in self.st.lock().unwrap().conns.values() {
            let _ = tx.send(Out::Close);
        }
    }
    pub fn set_refuse(&self, on: bool) {
        self.st.lock().unwrap().refuse = on;
    }
    /// Commands accepted from now on record their events but lose live delivery.
    pub fn set_withhold(&self, on: bool) {
        self.st.lock().unwrap().withhold = on;
    }
    pub fn stats(&self) -> (usize, usize) {
        let st = self.st.lock().unwrap();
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
        self.st.lock().unwrap().sessions.get(sid).map(f)
    }

    // ── network ──

    fn start_ticker(&self) {
        let hub = self.clone();
        tokio::spawn(async move {
            let mut iv = tokio::time::interval(Duration::from_millis(10));
            loop {
                iv.tick().await;
                let mut st = hub.st.lock().unwrap();
                let sids: Vec<String> = st.sessions.keys().cloned().collect();
                let now = Instant::now();
                for sid in sids {
                    st.flush_session(&hub.cfg, &sid, Some(now), &IngestOpts::default());
                }
                st.flush_index(&hub.cfg);
            }
        });
    }

    fn deliver_post(&self, conn: u64) {
        let mut st = self.st.lock().unwrap();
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
            let Ok((stream, _)) = listener.accept().await else {
                continue;
            };
            if self.st.lock().unwrap().refuse {
                drop(stream);
                self.emit(json!({"ev": "refused"}));
                continue;
            }
            n += 1;
            let (hub, conn) = (self.clone(), n);
            tokio::spawn(async move { hub.serve_stream(stream, conn).await });
        }
    }

    async fn serve_stream(&self, mut stream: tokio::net::TcpStream, conn: u64) {
        if let Some(o) = &self.cfg.http {
            if crate::http_routes::try_serve(&mut stream, &self.cfg.server, o).await {
                return;
            }
        }
        use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
        let cfg2 = self.cfg.server.clone();
        let cb = move |req: &Request, resp: Response| match check_upgrade(req, &cfg2) {
            Ok(()) => Ok(resp),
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
        let Ok(mut ws) =
            tokio_tungstenite::accept_hdr_async_with_config(stream, cb, Some(wscfg)).await
        else {
            return;
        };
        self.emit(json!({"ev": "conn_open", "conn": conn}));
        let (tx, mut rx) = unbounded_channel::<Out>();
        self.st.lock().unwrap().conns.insert(conn, tx);
        let handler = ConnHandler {
            hub: self.clone(),
            conn,
        };
        let mut scope = ConnectionScope::new(
            format!("conn-{conn}"),
            ClientMode::WebRemoteReplayable,
            self.cfg.server.host_caps.clone(),
        );
        loop {
            tokio::select! {
                m = ws.next() => {
                    let Some(Ok(m)) = m else { break };
                    match m {
                        Ws::Text(t) => match rpc::parse(&t) {
                            Ok(Message::Request { id, method, params }) => {
                                let out = dispatch(&mut scope, &handler, id, &method, params, now_ms());
                                if ws.send(Ws::text(out.to_json())).await.is_err() { break }
                                // ACK is on the wire; only now may this request's frames follow.
                                self.deliver_post(conn);
                            }
                            Ok(_) => {}
                            Err(e) => {
                                let _ = ws.send(Ws::text(Message::error(0, "proto.invalidPayload", &e.to_string(), None).to_json())).await;
                                break
                            }
                        },
                        Ws::Ping(p) => { let _ = ws.send(Ws::Pong(p)).await; }
                        Ws::Close(_) | Ws::Binary(_) => break,
                        _ => {}
                    }
                }
                o = rx.recv() => match o {
                    None | Some(Out::Close) => { let _ = ws.close(None).await; break }
                    Some(Out::Text(s)) => { if ws.send(Ws::text(s)).await.is_err() { break } }
                }
            }
        }
        self.emit(json!({"ev": "conn_close", "conn": conn}));
        self.uploads.lock().unwrap().drop_connection(conn);
        let mut st = self.st.lock().unwrap();
        st.conns.remove(&conn);
        st.subs.remove(&conn);
        st.post.remove(&conn);
        st.index_post.remove(&conn);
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

fn fault(f: crate::attachments::Fault) -> (String, String) {
    (f.0.to_string(), f.1)
}

impl Hub {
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
        let mut up = self.uploads.lock().unwrap();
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
                up.begin(conn, bp, now).map_err(fault)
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
                up.commit(conn, &req("uploadId")?, &req("sessionId")?, now)
                    .map_err(fault)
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
        let allowed = self
            .cfg
            .allowed_roots
            .iter()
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
        let mut c = self.fsx.lock().unwrap();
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
}

impl Handler for ConnHandler {
    fn handle(&self, scope: &mut ConnectionScope, m: &str, p: Value) -> HResult {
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
            let mut e = json!({"ev": ev, "base": p.get("base").cloned().unwrap_or(Value::Null),
                "force": p.get("forceSnapshot").and_then(Value::as_bool).unwrap_or(false),
                "topic": p.get("topic").cloned().unwrap_or(Value::Null)});
            if ev == "command" {
                // Test-harness observability: the envelope's identity and payload.
                e["commandId"] = p.get("commandId").cloned().unwrap_or(Value::Null);
                e["type"] = p.get("type").cloned().unwrap_or(Value::Null);
                e["payload"] = p.get("payload").cloned().unwrap_or(Value::Null);
            }
            hub.emit(e);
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
            let mut st = hub.st.lock().unwrap();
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
        if let Some(r) = cfg.services.dispatch(m, p.clone()) {
            return r;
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
        let mut st = hub.st.lock().unwrap();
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
                Ok(st.sessions[&sid].rows_range(before, limit))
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
                if let Some(cid) = raw.get("clientId").and_then(Value::as_str) {
                    scope
                        .check_command_client(cid)
                        .map_err(|f| err(f.0, "client mismatch"))?;
                }
                let sid = raw
                    .get("sessionId")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                if let Some(s) = &sid {
                    // known sessions only; an unknown id is answered by the inbox (sessionNotFound)
                    let _ = st.ensure_session(cfg, s);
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
                        Decision::Ack(a) => (a, None),
                        Decision::Execute(env, ack) => {
                            let esid = env.session_id.clone().unwrap_or_default();
                            let res: ExecResult = match sessions.get(&esid) {
                                Some(pb) => cfg.executor.execute(&env, pb),
                                None => cfg.executor.execute_detached(&env),
                            };
                            let hidden = res.hidden || *withhold;
                            let events = res.events.clone();
                            let fin = inbox.settle(&env, ack, &res);
                            (fin, Some((esid, events, hidden)))
                        }
                    }
                };
                if let Some((esid, events, hidden)) = effects {
                    let opts = IngestOpts {
                        hidden,
                        ..Default::default()
                    };
                    for ev in events {
                        let _ = st.ingest(cfg, &esid, vec![ev], &opts);
                    }
                }
                serde_json::to_value(&ack)
                    .map_err(|e| err("fault.command.executionFailed", &e.to_string()))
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
