//! Host service channels (the original `ChannelServer` services) exposed over the JSON-RPC hub.
//!
//! Naming: original `channel` + `command` become the method `host/<channel>/<command>`
//! (e.g. `host/zcode-session/createSession`). Params and results are the original
//! TS shapes (`packages/services/src/<svc>/*.ts`). Errors use `fault.service.*`.
//! `host/_methods` lists every registered method (coverage probe).
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub type SvcResult = Result<Value, (String, String)>;
pub const PREFIX: &str = "host/";


/// Required string param; `proto.invalidPayload` when missing or not a string.
pub fn req_str(o: &Map<String, Value>, key: &str) -> Result<String, (String, String)> {
    o.get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| invalid(key))
}

pub fn svc_err(code: &str, msg: &str) -> (String, String) {
    (code.to_string(), msg.to_string())
}
fn invalid(msg: &str) -> (String, String) {
    svc_err("proto.invalidPayload", msg)
}

/// Push channel from services to connected clients: `(channel, event, data)`.
/// The hub delivers it as `{"event":"host/event","payload":{channel,event,data}}` to every
/// connection that called `host/_subscribe {channels:[..]}` for that channel.
thread_local! {
    static CURRENT_CONN: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

/// Run `f` with `conn` as the calling WebSocket connection (set by the hub around host-service dispatch).
/// Calls made without a connection (the agent's own tools, tests) see `None`.
pub fn with_conn<R>(conn: u64, f: impl FnOnce() -> R) -> R {
    let prev = CURRENT_CONN.with(|c| c.replace(Some(conn)));
    let r = f();
    CURRENT_CONN.with(|c| c.set(prev));
    r
}

/// The connection that issued the host-service call being handled, if any.
pub fn current_conn() -> Option<u64> {
    CURRENT_CONN.with(|c| c.get())
}

pub type EventSink = Arc<dyn Fn(&str, &str, Value) + Send + Sync>;
pub const HOST_EVENT: &str = "host/event";

/// Envelope admission hook for service-originated commands (the bots channel submitting a
/// group input as `sendText`): takes a raw command envelope, returns the ack. Installed once
/// by the hub; services keep it behind a shared slot so install order does not matter.
pub type CommandSubmitter = Arc<dyn Fn(Value) -> Result<Value, String> + Send + Sync>;

/// One original service channel.
/// Cross-channel dispatch a service can use to call a sibling channel (`channel`, `command`).
pub type DispatchFn = Arc<dyn Fn(&str, &str, Value) -> Option<SvcResult> + Send + Sync>;

pub trait Service: Send + Sync {
    /// Called once by the hub before serving; services that push keep the sink.
    fn set_event_sink(&self, _sink: EventSink) {}
    /// Called once by the hub before serving; services that admit their own commands keep it.
    fn set_command_submitter(&self, _s: CommandSubmitter) {}
    /// Called by the registrar with a dispatcher over the whole registry; default ignores it.
    fn set_dispatch(&self, _d: DispatchFn) {}
    /// A WebSocket connection closed; services that bind resources to connections release them here.
    fn connection_closed(&self, _conn: u64) {}
    fn channel(&self) -> &'static str;
    fn commands(&self) -> &'static [&'static str];
    fn call(&self, command: &str, params: Value) -> SvcResult;
}

#[derive(Default, Clone)]
pub struct ServiceRegistry {
    by_channel: BTreeMap<&'static str, Arc<dyn Service>>,
}

impl ServiceRegistry {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn register(&mut self, s: Arc<dyn Service>) {
        self.by_channel.insert(s.channel(), s);
    }
    /// Registry with the built-in services this crate implements.
    pub fn with_defaults() -> Self {
        let mut r = Self::new();
        r.register(Arc::new(ZCodeSessionService::default()));
        r.register(Arc::new(files::FileService::new()));
        r.register(Arc::new(media_preview::MediaPreviewService::new()));
        r.register(Arc::new(memory::MemoryService::new()));
        r.register(Arc::new(system::SystemService::new()));
        r.register(Arc::new(onboarding_record::OnboardingRecordService::new()));
        r.register(Arc::new(feedback::FeedbackService::new()));
        r.register(Arc::new(client_config::ClientConfigService::new()));
        r.register(Arc::new(git::GitService::new()));
        r.register(Arc::new(git_checkpoint::GitCheckpointService::new()));
        r.register(Arc::new(terminal::TerminalService::new()));
        r.register(Arc::new(highlight::HighlightService::new()));
        r.register(Arc::new(review::ReviewService::new()));
        r.register(Arc::new(watcher::WatcherService::new()));
        r
    }
    pub fn set_event_sink(&self, sink: EventSink) {
        for s in self.by_channel.values() {
            s.set_event_sink(sink.clone());
        }
    }
    pub fn set_command_submitter(&self, s: CommandSubmitter) {
        for svc in self.by_channel.values() {
            svc.set_command_submitter(s.clone());
        }
    }
    /// The service registered for a channel, if any (registration-time wiring).
    pub fn get(&self, ch: &str) -> Option<Arc<dyn Service>> {
        self.by_channel.get(ch).cloned()
    }
    /// Every registered service. The registry is the only place that knows them all, so a check that
    /// has to look at the surface as a whole reads them from here rather than keeping a second list
    /// beside it - a second list drifts exactly the way a declared/dispatched pair drifts.
    pub fn services(&self) -> Vec<Arc<dyn Service>> {
        self.by_channel.values().cloned().collect()
    }
    pub fn methods(&self) -> Vec<String> {
        self.by_channel
            .values()
            .flat_map(|s| {
                s.commands()
                    .iter()
                    .map(move |c| format!("{PREFIX}{}/{c}", s.channel()))
            })
            .collect()
    }
    pub fn connection_closed(&self, conn: u64) {
        for s in self.by_channel.values() {
            s.connection_closed(conn);
        }
    }
    /// `None` if `method` is not a host method at all.
    pub fn dispatch(&self, method: &str, params: Value) -> Option<SvcResult> {
        let rest = method.strip_prefix(PREFIX)?;
        if rest == "_methods" {
            return Some(Ok(json!({"methods": self.methods()})));
        }
        let (ch, cmd) = rest.split_once('/')?;
        let Some(s) = self.by_channel.get(ch) else {
            return Some(Err(svc_err("fault.service.unknownChannel", ch)));
        };
        if !s.commands().contains(&cmd) {
            return Some(Err(svc_err(
                "fault.service.unknownCommand",
                &format!("{ch}/{cmd}"),
            )));
        }
        Some(s.call(cmd, params))
    }
}

// ---------------------------------------------------------------- zcode-session

const MODES: &[&str] = &["plan", "build", "edit", "yolo", "guarded", "auto", "twop"];

struct Sess {
    info: Map<String, Value>,
    deferred: bool,
    thought: Option<String>,
    revision: u64,
    messages: Vec<Value>,
    events: Vec<Value>,
}

#[derive(Default)]
struct Inner {
    next: u64,
    sessions: BTreeMap<String, Sess>,
}

/// In-memory `IZCodeSessionService` (channel `zcode-session`). Persistence and the live CLI
/// runtime are layered behind it later; shapes and CAS rules mirror the original.
#[derive(Default)]
pub struct ZCodeSessionService {
    st: Mutex<Inner>,
    backend: Option<Arc<dyn SessionBackend>>,
    /// Model catalog source handed in at construction by the host that owns the
    /// provider directory, read once per snapshot. A source rather than a value
    /// because the directory's ruleset is refreshed at runtime: a value captured
    /// at construction keeps answering with the models that existed at startup.
    /// `None` keeps the previous behaviour: no available models and therefore no
    /// reasoning levels in the snapshot.
    catalog: Option<reev_services::rpc::ModelCatalogSource>,
}
impl ZCodeSessionService {
    /// Supply a fixed model catalog once, at construction. Entries are the hub
    /// directory's own shape (`ProviderDirectory::catalog`), so a reasoning
    /// level has one spelling on the wire rather than two. A host whose catalog
    /// can change passes `with_model_catalog_source` instead.
    pub fn with_model_catalog(self, catalog: Value) -> Self {
        self.with_model_catalog_source(Arc::new(move || catalog.clone()))
    }

    /// Supply the catalog source, read every time a snapshot is built.
    pub fn with_model_catalog_source(mut self, source: reev_services::rpc::ModelCatalogSource) -> Self {
        self.catalog = Some(source);
        self
    }
}

/// Live runtime behind `zcode-session`: forwards a CLI protocol method (`session/create`, ...).
pub trait SessionBackend: Send + Sync {
    fn forward(&self, method: &str, params: Value) -> SvcResult;
    /// Called once with the hub's push sink; backends that receive agent notifications and
    /// host requests (permission, user input) keep it and push `{sessionId, event}` payloads.
    fn attach(&self, _sink: EventSink) {}
    /// Answer a pending permission / user-input interaction (`resolveInteraction`).
    fn resolve_interaction(&self, _params: Value) -> SvcResult {
        Err(svc_err("fault.session.unsupported", "resolveInteraction"))
    }
    /// Pause one waiting question's countdown (`snoozeInteractionAutoResolution`). A prompt that is
    /// not waiting answers with `snoozed: false` and its state, which is an answer rather than an
    /// error - the caller decides whether to draw that as a refusal.
    fn snooze_interaction_auto_resolution(&self, _params: Value) -> SvcResult {
        Err(svc_err("fault.session.unsupported", "snoozeInteractionAutoResolution"))
    }
}

/// session-service command -> CLI protocol method (`zcodeProtocolMethods`).
/// session-service command -> CLI protocol method (`zcodeProtocolMethods`). One table, read by the
/// lookup below and by anything that has to enumerate the delegation - the surface gate does, so a
/// method added here and left out of `commands()` cannot hide.
pub const CLI_METHODS: &[(&str, &str)] = &[
    ("createSession", "session/create"),
    ("importSession", "session/import"),
    ("createSelectionSideSession", "session/createSelectionSideSession"),
    ("resumeSession", "session/resume"),
    ("listSessions", "session/list"),
    ("readSession", "session/read"),
    ("readSessionMessages", "session/messages"),
    ("readSessionEvents", "session/events"),
    ("closeSession", "session/close"),
    ("deleteSession", "session/delete"),
    ("setModel", "session/setModel"),
    ("setThoughtLevel", "session/setThoughtLevel"),
    ("setMode", "session/setMode"),
    ("sendMessage", "session/send"),
    ("stopSession", "session/stop"),
    ("compactSession", "session/compact"),
    ("forkSession", "session/fork"),
    ("setPlanEnabled", "session/setPlanEnabled"),
    ("cancelBackgroundTask", "session/cancelBackgroundTask"),
    ("readSessionUsage", "session/usage"),
    ("readModelTrajectory", "session/trajectory"),
    ("readSessionTodos", "session/todos"),
    ("listSubagents", "session/subagents"),
    ("readWorkspacePresentation", "workspace/readPresentation"),
    ("renameSession", "session/rename"),
    ("setSessionPinned", "session/setPinned"),
    ("setSessionArchived", "session/setArchived"),
    ("queueList", "session/queue"),
    ("sendQueuedNow", "session/sendQueuedNow"),
    ("editQueueItem", "session/editQueueItem"),
    ("reorderQueueItem", "session/reorderQueueItem"),
    ("deleteQueueItem", "session/deleteQueueItem"),
    ("setAutoDrain", "session/setAutoDrain"),
    ("setFollowupMode", "session/setFollowupMode"),
    ("retryTurn", "session/retryTurn"),
    ("continueTurn", "session/continue"),
    ("editUserQuery", "session/editUserQuery"),
    ("sendGoalCommand", "session/sendGoalCommand"),
    ("pauseGoal", "session/pauseGoal"),
    ("resumeGoal", "session/resumeGoal"),
    ("discardSharedContext", "session/discardSharedContext"),
    ("setAssistantFeedback", "session/setAssistantFeedback"),
    ("setHighspeedMetrics", "session/setHighspeedMetrics"),
    ("applyFileRewind", "session/applyFileRewind"),
    ("previewFileRewind", "session/previewFileRewind"),
    // memory approval (engine memwrite.rs): the proposal flow has no CLI counterpart
    ("proposeMemory", "memory/propose"),
    ("approveMemory", "memory/approve"),
    ("rejectMemory", "memory/reject"),
    ("undoMemory", "memory/undo"),
    ("pendingMemory", "memory/pending"),
];

pub fn cli_method_for(cmd: &str) -> Option<&'static str> {
    CLI_METHODS.iter().find(|(c, _)| *c == cmd).map(|(_, m)| *m)
}

/// The CLI wraps lists in objects; the service interface (`IZCodeSessionService`) returns bare
/// arrays and `void`. Snapshots pass through unchanged.
fn unwrap_cli_result(cmd: &str, v: Value) -> Value {
    let take = |k: &str, v: &Value| v.get(k).cloned().unwrap_or(Value::Array(vec![]));
    match cmd {
        "listSessions" => take("sessions", &v),
        "readSessionMessages" => take("messages", &v),
        "readSessionEvents" => take("events", &v),
        "pendingMemory" => take("proposals", &v),
        "closeSession" | "deleteSession" => Value::Null,
        _ => v,
    }
}

impl ZCodeSessionService {
    /// Session service backed by the live CLI instead of the in-memory store.
    pub fn with_backend(b: Arc<dyn SessionBackend>) -> Self {
        Self { st: Mutex::default(), backend: Some(b), catalog: None }
    }
}

impl SessionBackend for crate::cli_bridge::CliClient {
    fn forward(&self, method: &str, params: Value) -> SvcResult {
        use crate::cli_bridge::{CliError, DEFAULT_REQUEST_TIMEOUT};
        self.request(method, params, DEFAULT_REQUEST_TIMEOUT).map_err(|e| match e {
            CliError::Remote { code, message, .. } => svc_err("fault.cli.remote", &format!("{code}: {message}")),
            CliError::Timeout(m) => svc_err("fault.cli.timeout", &m),
            CliError::Closed(m) => svc_err("fault.cli.closed", &m),
            CliError::Io(m) => svc_err("fault.cli.io", &m),
        })
    }
}

/// Any `reev_agent_core::AgentClient` (in-process engine or a `CliClient` adapter) as the session
/// backend. This is the hub switch: `ZCodeSessionService::with_backend(Arc::new(AgentBackend::new(client)))`.
///
/// Push events (channel `zcode-session`, event `event`, data `{sessionId, event}`), same union as the
/// original `ZCodeSessionServiceEvent`: `permission.request`, `userInput.request`, `state.updated`.
/// The UI answers with the `resolveInteraction` command.
pub struct AgentBackend {
    pub agent: Arc<dyn reev_agent_core::AgentClient>,
    pending: Arc<Mutex<BTreeMap<String, PendingInteraction>>>,
    /// The run's other end: called with `(conversationId, outcome)` for every turn that ends on this
    /// backend, where `outcome` is the engine's own event type verbatim (`turn.completed`, `turn.error`,
    /// `turn.interrupted`). Separate from `attach`'s sink on purpose: the sink is a client broadcast that
    /// exists only once something subscribes, and a turn that ends with nobody watching still has to close
    /// whatever started it.
    turn_end: Arc<Mutex<Option<Arc<dyn Fn(&str, &str) + Send + Sync>>>>,
}

struct PendingInteraction {
    protocol_id: Value,
    permission_options: Vec<Value>,
}

impl AgentBackend {
    pub fn new(agent: Arc<dyn reev_agent_core::AgentClient>) -> Self {
        Self { agent, pending: Arc::default(), turn_end: Arc::default() }
    }

    /// Register the consumer of finished turns. Set at boot by whoever owns one (the idle-time host), so a
    /// turn that ends is closed whether or not the screen that would show it was ever opened.
    pub fn on_turn_end(&self, f: Arc<dyn Fn(&str, &str) + Send + Sync>) {
        *crate::lock_recover(&self.turn_end) = Some(f);
    }
}

impl SessionBackend for AgentBackend {
    /// `{requestId}`, or `{interactionId}` which is what the client sends today -> the engine's
    /// `interaction/snoozeAutoResolution`, the surface that owns the countdown.
    fn snooze_interaction_auto_resolution(&self, p: Value) -> SvcResult {
        let rid = p
            .get("requestId")
            .or_else(|| p.get("interactionId"))
            .and_then(Value::as_str)
            .ok_or_else(|| invalid("requestId"))?
            .to_string();
        self.forward("interaction/snoozeAutoResolution", json!({"requestId": rid}))
    }

    fn forward(&self, method: &str, params: Value) -> SvcResult {
        use reev_agent_core::AgentError;
        self.agent.request(method, params).map_err(|e| match e {
            AgentError::Rpc(r) => svc_err("fault.cli.remote", &format!("{}: {}", r.code, r.message)),
            AgentError::Closed(m) => svc_err("fault.cli.closed", &m),
        })
    }

    fn attach(&self, sink: EventSink) {
        let s1 = sink.clone();
        let turn_end = self.turn_end.clone();
        self.agent.set_notification_handler(Arc::new(move |m: &str, p: Value| {
            if m == "session/event" {
                // The turn's own end, before the event is mirrored anywhere: the consumer of finished turns
                // reads the engine's event type and the session it happened on, and nothing else.
                if let Some(kind) = p.pointer("/event/type").and_then(Value::as_str) {
                    if matches!(kind, "turn.completed" | "turn.error" | "turn.interrupted") {
                        if let (Some(cb), Some(sid)) = (crate::lock_recover(&turn_end).clone(), p.get("sessionId").and_then(Value::as_str)) {
                            cb(sid, kind);
                        }
                    }
                }
                // CLI event envelope, already converted by the engine
                let sid = p.get("sessionId").cloned().unwrap_or(Value::Null);
                if let Some((name, data)) = model_switch::mirror_model_event(&p["event"]) {
                    // overlay49: model-switch events also go out as hub broadcasts on channel `model`
                    // (event name without the `model.` prefix, e.g. `switchApplied`)
                    let short = name.strip_prefix("model.").unwrap_or(&name);
                    s1(model_switch::EVENT_CHANNEL, short, json!({"sessionId": sid.clone(), "data": data}));
                }
                s1("zcode-session", "event", json!({"sessionId": sid, "event": {"type": "session.event", "event": p["event"]}}));
            } else if m == "session/telemetry" {
                // ephemeral v4 facts (hookInvocation, model.request.status)
                let sid = p.get("sessionId").cloned().unwrap_or(Value::Null);
                s1("zcode-session", "telemetry", json!({"sessionId": sid, "fact": p["fact"]}));
            } else if m == "mcp-apps/toolResult" {
                // o56: engine announces a UI-carrying MCP tool result; forward to the shell's plugin pane.
                let sid = p.get("sessionId").cloned().unwrap_or(Value::Null);
                s1("mcp-apps", "toolResult", json!({"sessionId": sid, "toolCallId": p["toolCallId"], "serverName": p["serverName"], "ui": p["ui"], "input": p["input"]}));
            } else if m == "mcp-apps/uiMessage" {
                // o56: guest -> server bridge replies/notifications for the iframe host.
                let sid = p.get("sessionId").cloned().unwrap_or(Value::Null);
                s1("mcp-apps", "uiMessage", json!({"sessionId": sid, "serverName": p["serverName"], "message": p["message"]}));
            } else if m == "state.updated" {
                let sid = p.get("sessionId").cloned().unwrap_or(Value::Null);
                s1("zcode-session", "event", json!({"sessionId": sid, "event": {"type": "state.updated", "notification": p}}));
            }
        }));
        let pending = self.pending.clone();
        self.agent.set_request_handler(Arc::new(move |id: Value, m: &str, p: Value| {
            let kind = match m {
                "interaction/requestPermission" => "permission.request",
                "interaction/requestUserInput" => "userInput.request",
                _ => return,
            };
            let rid = p.get("requestId").and_then(Value::as_str).unwrap_or("").to_string();
            let options = p.get("options").and_then(Value::as_array).cloned().unwrap_or_default();
            crate::lock_recover(&pending).insert(rid, PendingInteraction { protocol_id: id, permission_options: options });
            let sid = p.get("sessionId").cloned().unwrap_or(Value::Null);
            sink("zcode-session", "event", json!({"sessionId": sid, "event": {"type": kind, "request": p}}));
        }));
    }

    /// `{requestId, answer:{optionId, content?}}` for permissions (also accepts top-level
    /// `optionId`), or `{requestId, answer:{action:"accept"|"decline"|"cancel", content?, reason?}}`
    /// for user input. On permission answers an optional `content` map (the workflow
    /// confirmation's `{subagent_model, max_concurrency}` settings, zcode `onRespond(...,
    /// content)`) is forwarded verbatim; the engine owns validation and semantics.
    fn resolve_interaction(&self, p: Value) -> SvcResult {
        let rid = p.get("requestId").or_else(|| p.get("interactionId")).and_then(Value::as_str).ok_or_else(|| invalid("requestId"))?.to_string();
        let ans = p.get("answer").cloned().unwrap_or_else(|| p.clone());
        let pend = crate::lock_recover(&self.pending).remove(&rid).ok_or_else(|| svc_err("fault.session.interactionNotPending", &rid))?;
        let result = if let Some(opt) = ans.get("optionId").and_then(Value::as_str) {
            let o = pend.permission_options.iter().find(|o| o.get("optionId").and_then(Value::as_str) == Some(opt));
            let Some(o) = o else {
                crate::lock_recover(&self.pending).insert(rid.clone(), pend);
                return Err(invalid("optionId"));
            };
            let mut r = o.get("response").cloned().unwrap_or_else(|| json!({"decision": "deny"}));
            r["optionId"] = json!(opt);
            // Workflow confirmation settings ride the allow answer as an optional content
            // map ({subagent_model, max_concurrency}); forward it untouched when present.
            if let Some(c) = ans.get("content") {
                r["content"] = c.clone();
            }
            r
        } else {
            let action = ans.get("action").and_then(Value::as_str).unwrap_or("cancel");
            let mut r = json!({"action": action});
            if let Some(c) = ans.get("content") {
                r["content"] = c.clone();
            }
            if let Some(x) = ans.get("reason") {
                r["reason"] = x.clone();
            }
            r
        };
        self.agent.respond(&pend.protocol_id, result);
        Ok(json!({}))
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn target(p: &Value) -> Result<(String, Option<String>, String), (String, String)> {
    let o = p.as_object().ok_or_else(|| invalid("params"))?;
    let path = o
        .get("workspacePath")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| invalid("workspacePath"))?;
    let ident = o
        .get("workspaceIdentity")
        .and_then(Value::as_str)
        .map(String::from);
    let key = ident.clone().unwrap_or_else(|| path.to_string());
    Ok((path.to_string(), ident, key))
}
fn sid(p: &Value) -> Result<String, (String, String)> {
    p.get("sessionId")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .ok_or_else(|| invalid("sessionId"))
}
fn check_mode(m: &Value) -> Result<String, (String, String)> {
    m.as_str()
        .filter(|s| MODES.contains(s))
        .map(String::from)
        .ok_or_else(|| invalid("mode"))
}

impl ZCodeSessionService {
    fn snapshot(&self, s: &Sess, message_limit: Option<usize>) -> Value {
        let info = Value::Object(s.info.clone());
        let mode = s.info["mode"].clone();
        let status = s.info["status"].clone();
        let id = s.info["sessionId"].clone();
        let msgs: Vec<Value> = match message_limit {
            Some(n) if s.messages.len() > n => s.messages[s.messages.len() - n..].to_vec(),
            _ => s.messages.clone(),
        };
        let mut model = Map::new();
        // The catalog is the hub directory's own entries (`ProviderDirectory::catalog`):
        // {ref, label, providerLabel, contextWindow, supportsImage, reasoning:{levels,defaultLevel}}.
        // With no catalog the snapshot carries no available models at all, which is what
        // every host that has none did before.
        // Read per snapshot, not once at construction: the directory's ruleset can be
        // refreshed while the app runs, and the composer has to see it without a restart.
        model.insert(
            "available".into(),
            self.catalog.as_ref().map(|read| read()).unwrap_or_else(|| json!([])),
        );
        if let Some(m) = s.info.get("model") {
            model.insert("current".into(), m.clone());
        }
        // No `available` key: nothing ever read it. A model's levels live on its
        // `reasoning.levels`, and this one was written for a consumer that was
        // never built.
        let mut thought = json!({"enabled": s.thought.is_some()});
        if let Some(t) = &s.thought {
            thought["current"] = json!(t);
        }
        json!({
            "protocol": {"name": "ZCode Protocol", "version": 1},
            "session": info,
            "settings": {"model": model, "thoughtLevel": thought, "mode": {"current": mode.clone()}},
            "projection": {"sessionId": id, "status": status, "mode": mode,
                "turnCount": 0, "totalTokenCount": 0, "contextUsed": 0, "contextWindow": 0,
                "pendingPermissions": [], "activeToolCalls": [], "backgroundJobs": []},
            "runtime": {"eventSeq": s.events.len(), "stateRevision": s.revision, "pendingRequestIds": []},
            "messages": msgs,
        })
    }

    fn with_session<R>(
        &self,
        p: &Value,
        f: impl FnOnce(&mut Sess) -> Result<R, (String, String)>,
    ) -> Result<R, (String, String)> {
        let id = sid(p)?;
        let mut st = crate::lock_recover(&self.st);
        let s = st
            .sessions
            .get_mut(&id)
            .ok_or_else(|| svc_err("fault.session.notFound", &id))?;
        f(s)
    }

    fn cas(s: &Sess, p: &Value) -> Result<(), (String, String)> {
        if let Some(e) = p.get("expectedRevision").and_then(Value::as_u64) {
            if e != s.revision {
                return Err(svc_err(
                    "fault.session.revisionConflict",
                    &format!("expected {e}, current {}", s.revision),
                ));
            }
        }
        Ok(())
    }
}

impl Service for ZCodeSessionService {
    fn channel(&self) -> &'static str {
        "zcode-session"
    }
    fn commands(&self) -> &'static [&'static str] {
        &[
            "initializeWorkspace",
            "getWorkspaceRuntimeIdentity",
            "readWorkspacePresentation",
            "createSession",
            "importSession",
            "createSelectionSideSession",
            "resumeSession",
            "listSessions",
            "readSession",
            "readSessionMessages",
            "readSessionEvents",
            "promoteDeferredDraftSession",
            "closeSession",
            "deleteSession",
            "closeDeferredDraftSession",
            "setModel",
            "setThoughtLevel",
            "setMode",
            "respondProviderRuntimeHeaders",
            "resolveInteraction",
            "snoozeInteractionAutoResolution",
            "sendMessage",
            "stopSession",
            "compactSession",
            "forkSession",
            "setPlanEnabled",
            "cancelBackgroundTask",
            "readSessionUsage",
            "readModelTrajectory",
            "readSessionTodos",
            "listSubagents",
            "renameSession",
            "setSessionPinned",
            "setSessionArchived",
            "queueList",
            "sendQueuedNow",
            "editQueueItem",
            "reorderQueueItem",
            "deleteQueueItem",
            "setAutoDrain",
            "setFollowupMode",
            "retryTurn",
            "continueTurn",
            "editUserQuery",
            "sendGoalCommand",
            "pauseGoal",
            "resumeGoal",
            "discardSharedContext",
            "setAssistantFeedback",
            "setHighspeedMetrics",
            "proposeMemory",
            "approveMemory",
            "rejectMemory",
            "undoMemory",
            "pendingMemory",
            "applyFileRewind",
            "previewFileRewind",
        ]
    }

    fn set_event_sink(&self, sink: EventSink) {
        if let Some(b) = &self.backend {
            b.attach(sink);
        }
    }

    fn call(&self, cmd: &str, p: Value) -> SvcResult {
        if cmd == "resolveInteraction" {
            return match &self.backend {
                Some(b) => b.resolve_interaction(p),
                None => Err(svc_err("fault.session.unsupported", "resolveInteraction")),
            };
        }
        if cmd == "snoozeInteractionAutoResolution" {
            return match &self.backend {
                Some(b) => b.snooze_interaction_auto_resolution(p),
                None => Err(svc_err("fault.session.unsupported", "snoozeInteractionAutoResolution")),
            };
        }
        if let (Some(b), Some(m)) = (&self.backend, cli_method_for(cmd)) {
            let r = b.forward(m, p.clone());
            // the engine has no workspace presentation; fall back to the local one
            let local_fallback = cmd == "readWorkspacePresentation" && r.is_err();
            if !local_fallback {
                return r.map(|v| unwrap_cli_result(cmd, v));
            }
        }
        match cmd {
            "initializeWorkspace" => {
                let (_, _, key) = target(&p)?;
                Ok(json!({"available": true, "workspaceKey": key,
                    "protocolName": "ZCode Protocol", "protocolVersion": 1, "transportKind": "websocket"}))
            }
            "getWorkspaceRuntimeIdentity" => {
                let (_, _, key) = target(&p)?;
                Ok(json!({"generation": 1, "identity": format!("hub:{key}"), "workspaceKey": key}))
            }
            "readWorkspacePresentation" => {
                let (path, ident, key) = target(&p)?;
                let name = path.rsplit('/').find(|s| !s.is_empty()).unwrap_or(&path);
                Ok(json!({"workspacePath": path, "workspaceIdentity": ident,
                    "workspaceKey": key, "label": name}))
            }
            "createSession" => {
                let (path, ident, key) = target(&p)?;
                let mode = match p.get("mode") {
                    None | Some(Value::Null) => "build".to_string(),
                    Some(m) => check_mode(m)?,
                };
                let deferred = p.get("persistence").and_then(Value::as_str) == Some("deferred");
                let mut st = crate::lock_recover(&self.st);
                let id = match p.get("sessionId").and_then(Value::as_str) {
                    Some(i) if !i.is_empty() => i.to_string(),
                    _ => {
                        st.next += 1;
                        format!("sess-{:x}-{}", now_ms(), st.next)
                    }
                };
                if st.sessions.contains_key(&id) {
                    return Err(svc_err("fault.session.exists", &id));
                }
                let now = now_ms();
                let mut ws = json!({"workspacePath": path, "workspaceKey": key});
                if let Some(i) = ident {
                    ws["workspaceIdentity"] = json!(i);
                }
                let mut info = Map::new();
                info.insert("sessionId".into(), json!(id));
                info.insert("workspace".into(), ws);
                if let Some(v) = p.get("parentSessionId") {
                    info.insert("parentSessionId".into(), v.clone());
                }
                info.insert("sessionKind".into(), json!("interactive"));
                info.insert("title".into(), json!(""));
                info.insert("titleSource".into(), json!("default"));
                info.insert("mode".into(), json!(mode));
                info.insert("status".into(), json!("idle"));
                if let Some(m) = p.get("model") {
                    info.insert("model".into(), m.clone());
                }
                info.insert("createdAt".into(), json!(now));
                info.insert("updatedAt".into(), json!(now));
                let s = Sess {
                    info,
                    deferred,
                    thought: p
                        .get("thoughtLevel")
                        .and_then(Value::as_str)
                        .map(String::from),
                    revision: 0,
                    messages: vec![],
                    events: vec![],
                };
                let snap = self.snapshot(&s, None);
                st.sessions.insert(id, s);
                Ok(snap)
            }
            // Selection side chat (original SessionPane createSelectionSideSession): a child
            // session on the parent's workspace, inheriting model/mode/thought, linked via
            // parentSessionId. Params carry only the parent `sessionId`; delegates to the
            // createSession arm with synthesized params.
            "createSelectionSideSession" => {
                let parent_id = p
                    .get("sessionId")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| invalid("sessionId"))?;
                let (ws, mode, model, thought) = {
                    let st = crate::lock_recover(&self.st);
                    let s = st
                        .sessions
                        .get(parent_id)
                        .ok_or_else(|| svc_err("fault.session.notFound", parent_id))?;
                    (
                        s.info.get("workspace").cloned().unwrap_or_else(|| json!({})),
                        s.info.get("mode").cloned(),
                        s.info.get("model").cloned(),
                        s.thought.clone(),
                    )
                };
                let mut synth = json!({
                    "workspacePath": ws.get("workspacePath").cloned().unwrap_or(Value::Null),
                    "workspaceKey": ws.get("workspaceKey").cloned().unwrap_or(Value::Null),
                    "parentSessionId": parent_id,
                });
                if let Some(i) = ws.get("workspaceIdentity") {
                    synth["workspaceIdentity"] = i.clone();
                }
                if let Some(m) = mode {
                    synth["mode"] = m;
                }
                if let Some(m) = model {
                    synth["model"] = m;
                }
                if let Some(t) = thought {
                    synth["thoughtLevel"] = json!(t);
                }
                self.call("createSession", synth)
            }
            "resumeSession" | "readSession" => {
                target(&p)?;
                let limit = p
                    .get("messageLimit")
                    .and_then(Value::as_u64)
                    .map(|n| n as usize);
                self.with_session(&p, |s| {
                    if cmd == "resumeSession" {
                        if let Some(m) = p.get("model") {
                            s.info.insert("model".into(), m.clone());
                        }
                        if let Some(t) = p.get("thoughtLevel").and_then(Value::as_str) {
                            s.thought = Some(t.into());
                        }
                    }
                    Ok(self.snapshot(s, limit))
                })
            }
            "listSessions" => {
                let (_, _, key) = target(&p)?;
                let limit = p.get("limit").and_then(Value::as_u64).unwrap_or(u64::MAX) as usize;
                let st = crate::lock_recover(&self.st);
                let mut v: Vec<&Sess> = st
                    .sessions
                    .values()
                    .filter(|s| !s.deferred && s.info["workspace"]["workspaceKey"] == json!(key))
                    .collect();
                v.sort_by_key(|s| std::cmp::Reverse(s.info["updatedAt"].as_u64().unwrap_or(0)));
                Ok(Value::Array(
                    v.into_iter()
                        .take(limit)
                        .map(|s| Value::Object(s.info.clone()))
                        .collect(),
                ))
            }
            "readSessionMessages" => {
                target(&p)?;
                let after = p.get("afterMessageId").and_then(Value::as_str);
                let limit = p.get("limit").and_then(Value::as_u64).unwrap_or(u64::MAX) as usize;
                self.with_session(&p, |s| {
                    let start = match after {
                        None => 0,
                        Some(a) => s
                            .messages
                            .iter()
                            .position(|m| m["info"]["id"] == json!(a) || m["id"] == json!(a))
                            .map(|i| i + 1)
                            .unwrap_or(0),
                    };
                    Ok(Value::Array(
                        s.messages.iter().skip(start).take(limit).cloned().collect(),
                    ))
                })
            }
            "readSessionEvents" => {
                target(&p)?;
                let after = p.get("afterSeq").and_then(Value::as_u64).unwrap_or(0) as usize;
                let limit = p.get("limit").and_then(Value::as_u64).unwrap_or(u64::MAX) as usize;
                self.with_session(&p, |s| {
                    Ok(Value::Array(
                        s.events.iter().skip(after).take(limit).cloned().collect(),
                    ))
                })
            }
            "promoteDeferredDraftSession" => {
                target(&p)?;
                self.with_session(&p, |s| {
                    s.deferred = false;
                    Ok(Value::Null)
                })
            }
            "closeSession" => {
                target(&p)?;
                let id = sid(&p)?;
                crate::lock_recover(&self.st).sessions.remove(&id);
                Ok(Value::Null)
            }
            // in-memory mode has no files to purge; the backend path runs the real delete
            "deleteSession" => {
                target(&p)?;
                let id = sid(&p)?;
                crate::lock_recover(&self.st).sessions.remove(&id);
                Ok(Value::Null)
            }
            "closeDeferredDraftSession" => {
                target(&p)?;
                let id = sid(&p)?;
                let mut st = crate::lock_recover(&self.st);
                let is_draft = st.sessions.get(&id).map(|s| s.deferred).unwrap_or(false);
                if is_draft {
                    st.sessions.remove(&id);
                }
                Ok(json!(is_draft))
            }
            "setModel" => {
                target(&p)?;
                let m = p.get("model").cloned().ok_or_else(|| invalid("model"))?;
                if !m.is_object() {
                    return Err(invalid("model"));
                }
                self.with_session(&p, |s| {
                    Self::cas(s, &p)?;
                    s.info.insert("model".into(), m);
                    s.revision += 1;
                    s.info.insert("updatedAt".into(), json!(now_ms()));
                    Ok(self.snapshot(s, None))
                })
            }
            "setThoughtLevel" => {
                target(&p)?;
                self.with_session(&p, |s| {
                    Self::cas(s, &p)?;
                    s.thought = p
                        .get("thoughtLevel")
                        .and_then(Value::as_str)
                        .map(String::from);
                    s.revision += 1;
                    Ok(self.snapshot(s, None))
                })
            }
            "setMode" => {
                target(&p)?;
                let m = check_mode(p.get("mode").unwrap_or(&Value::Null))?;
                self.with_session(&p, |s| {
                    Self::cas(s, &p)?;
                    s.info.insert("mode".into(), json!(m));
                    s.revision += 1;
                    Ok(self.snapshot(s, None))
                })
            }
            "respondProviderRuntimeHeaders" => {
                target(&p)?;
                p.get("requestId")
                    .and_then(Value::as_str)
                    .ok_or_else(|| invalid("requestId"))?;
                self.with_session(&p, |_| Ok(Value::Null))
            }
            _ => Err(svc_err("fault.service.unknownCommand", cmd)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A name declared twice makes the surface read larger than it is, and one of the two entries is a
    /// command nobody can reach twice.
    #[test]
    fn no_service_declares_a_command_twice() {
        let reg = ServiceRegistry::with_defaults();
        let mut dupes = vec![];
        for s in reg.services() {
            let mut seen = std::collections::HashSet::new();
            for cmd in s.commands() {
                if !seen.insert(*cmd) {
                    dupes.push(format!("{}/{}", s.channel(), cmd));
                }
            }
        }
        assert!(dupes.is_empty(), "declared twice:\n  {}", dupes.join("\n  "));
    }
    fn ws() -> Value {
        json!({"workspacePath": "/w"})
    }
    fn with(extra: Value) -> Value {
        let mut o = ws();
        for (k, v) in extra.as_object().unwrap() {
            o[k] = v.clone();
        }
        o
    }
    fn call(r: &ServiceRegistry, c: &str, p: Value) -> SvcResult {
        r.dispatch(&format!("host/zcode-session/{c}"), p).unwrap()
    }

    #[test]
    fn non_host_method_is_not_handled() {
        assert!(ServiceRegistry::with_defaults()
            .dispatch("v4/ping", json!({}))
            .is_none());
    }
    /// This counts the methods of `ServiceRegistry::with_defaults()` - 14 services, 179 methods. It is
    /// NOT the production surface: `reev_hub::build_registry` hands the host 68 services and 541 methods
    /// (measured at fd51fdf1), because the hub registers the settings, task-group, extension and agent
    /// layers on top. The command-surface gate runs over that registry, in
    /// reev-hub/tests/surface_gate.rs, precisely because a gate here would prove 21% of the services.
    #[test]
    fn methods_probe_lists_all_registered() {
        let r = ServiceRegistry::with_defaults();
        let v = r.dispatch("host/_methods", json!({})).unwrap().unwrap();
        let methods: Vec<&str> = v["methods"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m.as_str().unwrap())
            .collect();
        // zcode-session + file, git, terminal, file-watcher + the
        // memory/system/media-preview/onboarding-record/feedback channels.
        // 179 is 178 plus zcode-session continueTurn, the command the max_tokens
        // banner's continue action dispatches to (session/continue).
        // Back to 179: the gate found zcode-session forwarding readToolMedia (session/toolMedia) with
        // no declaration, so dispatch refused it before the forward could happen. What was missing was
        // not a declaration - the entry has no reference command and no client that sends it, and the
        // engine command clients are told to reach is session/toolMedia under its own name. The forward
        // entry goes instead; a client and its entry land in one change, and the gate proves both ends
        // when they do.
        // 180 is 179 plus git-checkpoint listCheckpoints (host/git-checkpoint/listCheckpoints), added by
        // bad1e76e "git-checkpoint: listCheckpoints, so a timeline has ids to draw". A method registered
        // together with its client is exactly what this census is here to notice, so the number moves and
        // the method is named below rather than only counted.
        // 185 is 180 plus the five memory approval commands (memory/propose, approve, reject,
        // undo, pending) added with the approval dock; the client half lands in the same change.
        // 186 is 185 plus zcode-session readModelTrajectory (session/trajectory), added by
        // 14e2ad5c "trajectory sheet: feed it from session/trajectory" together with the client
        // that calls it.
        // 187 is 186 plus the session import route importSession (session/import), added by
        // 2539f6ae "feat(session): an import route that is idempotent on the source, not a second
        // create" together with the client that calls it. That commit left the census at 186; the
        // number and this line move here rather than in a re-cut of a commit already pushed.
        // 188 is 187 plus the snooze command snoozeInteractionAutoResolution, the badge tap's
        // request: the client sends it, the session service routes it to the engine's
        // interaction/snoozeAutoResolution, and the countdown registry answers. Both ends of the
        // wire land in one series, which is what this census is here to notice.
        // 189 is 188 plus the file rewind preview previewFileRewind (session/previewFileRewind), the
        // read-only query beside fileChanges: the client asks what a rewind of a row's turn would do,
        // and the host forwards the row's own turn to the engine's preview half. Added by f3b33c87
        // "rewind: the preview query answers on a real session", which left the census at 188; the
        // number and this line move here rather than in a re-cut of a commit already pushed.
        assert_eq!(methods.len(), 189);
        for m in [
            "host/file/readdir",
            "host/git/getRepositorySummary",
            "host/terminal/create",
            "host/file-watcher/watch",
            "host/memory/loadMemory",
            "host/system/info",
            "host/media-preview/prepare",
            "host/onboarding-record/shouldOnboard",
            "host/feedback/getDeviceSnapshot",
            "host/git-checkpoint/listCheckpoints",
            "host/zcode-session/previewFileRewind",
        ] {
            assert!(methods.contains(&m), "missing {m}");
        }
    }
    #[test]
    fn unknown_channel_and_command() {
        let r = ServiceRegistry::with_defaults();
        assert_eq!(
            r.dispatch("host/nope/x", json!({})).unwrap().unwrap_err().0,
            "fault.service.unknownChannel"
        );
        assert_eq!(
            call(&r, "bogus", ws()).unwrap_err().0,
            "fault.service.unknownCommand"
        );
    }
    #[test]
    fn create_list_read_close() {
        let r = ServiceRegistry::with_defaults();
        let s = call(&r, "createSession", with(json!({"mode": "plan"}))).unwrap();
        let id = s["session"]["sessionId"].as_str().unwrap().to_string();
        assert_eq!(s["protocol"]["version"], 1);
        assert_eq!(s["session"]["mode"], "plan");
        let l = call(&r, "listSessions", ws()).unwrap();
        assert_eq!(l.as_array().unwrap().len(), 1);
        let rd = call(&r, "readSession", with(json!({"sessionId": id}))).unwrap();
        assert_eq!(rd["session"]["sessionId"], json!(id));
        call(&r, "closeSession", with(json!({"sessionId": id}))).unwrap();
        assert_eq!(
            call(&r, "readSession", with(json!({"sessionId": id})))
                .unwrap_err()
                .0,
            "fault.session.notFound"
        );
    }
    #[test]
    fn selection_side_session_inherits_parent() {
        let r = ServiceRegistry::with_defaults();
        let s = call(&r, "createSession", with(json!({"mode": "plan"}))).unwrap();
        let pid = s["session"]["sessionId"].as_str().unwrap().to_string();
        let child = call(&r, "createSelectionSideSession", json!({"sessionId": pid})).unwrap();
        let cid = child["session"]["sessionId"].as_str().unwrap().to_string();
        assert_ne!(cid, pid);
        assert_eq!(child["session"]["mode"], "plan");
        assert_eq!(child["session"]["parentSessionId"], json!(pid));
        assert_eq!(
            child["session"]["workspace"]["workspaceKey"],
            s["session"]["workspace"]["workspaceKey"]
        );
        // Unknown parent is rejected.
        assert_eq!(
            call(&r, "createSelectionSideSession", json!({"sessionId": "nope"}))
                .unwrap_err()
                .0,
            "fault.session.notFound"
        );
        // The child shows up in the same workspace listing.
        let l = call(&r, "listSessions", ws()).unwrap();
        assert_eq!(l.as_array().unwrap().len(), 2);
    }
    #[test]
    fn cas_and_validation() {
        let r = ServiceRegistry::with_defaults();
        let s = call(&r, "createSession", ws()).unwrap();
        let id = s["session"]["sessionId"].clone();
        let ok = call(
            &r,
            "setMode",
            with(json!({"sessionId": id, "mode": "yolo", "expectedRevision": 0})),
        )
        .unwrap();
        assert_eq!(ok["settings"]["mode"]["current"], "yolo");
        assert_eq!(ok["runtime"]["stateRevision"], 1);
        let e = call(
            &r,
            "setMode",
            with(json!({"sessionId": id, "mode": "plan", "expectedRevision": 0})),
        )
        .unwrap_err();
        assert_eq!(e.0, "fault.session.revisionConflict");
        assert_eq!(
            call(&r, "setMode", with(json!({"sessionId": id, "mode": "zzz"})))
                .unwrap_err()
                .0,
            "proto.invalidPayload"
        );
        assert_eq!(
            call(&r, "createSession", json!({})).unwrap_err().0,
            "proto.invalidPayload"
        );
    }
    #[test]
    fn deferred_drafts_hidden_until_promoted() {
        let r = ServiceRegistry::with_defaults();
        let s = call(
            &r,
            "createSession",
            with(json!({"persistence": "deferred"})),
        )
        .unwrap();
        let id = s["session"]["sessionId"].clone();
        assert!(call(&r, "listSessions", ws())
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
        call(
            &r,
            "promoteDeferredDraftSession",
            with(json!({"sessionId": id})),
        )
        .unwrap();
        assert_eq!(
            call(&r, "listSessions", ws())
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            1
        );
        let d = call(
            &r,
            "createSession",
            with(json!({"persistence": "deferred"})),
        )
        .unwrap();
        let did = d["session"]["sessionId"].clone();
        assert_eq!(
            call(
                &r,
                "closeDeferredDraftSession",
                with(json!({"sessionId": did}))
            )
            .unwrap(),
            json!(true)
        );
    }
    #[test]
    fn permission_answer_forwards_content_verbatim() {
        use reev_agent_core::{AgentClient, AgentError, HostRequestFn, NotifyFn};
        #[derive(Default)]
        struct Capture {
            responses: Mutex<Vec<(Value, Value)>>,
        }
        impl AgentClient for Capture {
            fn request(&self, _: &str, _: Value) -> Result<Value, AgentError> {
                unreachable!("resolve only responds")
            }
            fn respond(&self, id: &Value, result: Value) {
                self.responses.lock().unwrap().push((id.clone(), result));
            }
            fn respond_error(&self, _: &Value, _: i64, _: &str) {}
            fn set_notification_handler(&self, _: NotifyFn) {}
            fn set_request_handler(&self, _: HostRequestFn) {}
            fn close(&self) {}
        }
        let cap = Arc::new(Capture::default());
        let b = AgentBackend::new(cap.clone());
        let opt = |id: &str, decision: &str| {
            json!({"optionId": id, "kind": id, "name": id, "response": {"decision": decision, "optionId": id}})
        };
        let pend = |b: &AgentBackend, rid: &str, pid: i64| {
            crate::lock_recover(&b.pending).insert(
                rid.to_string(),
                PendingInteraction { protocol_id: json!(pid), permission_options: vec![opt("allow_once", "allow"), opt("deny", "deny")] },
            );
        };
        // Allow answer carrying the workflow confirmation's settings map: forwarded untouched.
        pend(&b, "perm-1", 7);
        b.resolve_interaction(json!({"requestId": "perm-1", "answer": {"optionId": "allow_once", "content": {"subagent_model": "glm-4.6", "max_concurrency": 3}}}))
            .unwrap();
        // Bare allow answer: no content key appears.
        pend(&b, "perm-2", 8);
        b.resolve_interaction(json!({"requestId": "perm-2", "answer": {"optionId": "allow_once"}})).unwrap();
        // Content rides whatever option it arrived with; the bridge does not gate it to allow.
        pend(&b, "perm-3", 9);
        b.resolve_interaction(json!({"requestId": "perm-3", "answer": {"optionId": "deny", "content": {"note": "x"}}}))
            .unwrap();
        let got = cap.responses.lock().unwrap().clone();
        assert_eq!(got.len(), 3);
        assert_eq!(got[0].0, json!(7));
        assert_eq!(got[0].1["decision"], "allow");
        assert_eq!(got[0].1["optionId"], "allow_once");
        assert_eq!(got[0].1["content"], json!({"subagent_model": "glm-4.6", "max_concurrency": 3}));
        assert_eq!(got[1].0, json!(8));
        assert!(got[1].1.get("content").is_none(), "bare answer gains no content key");
        assert_eq!(got[2].1["decision"], "deny");
        assert_eq!(got[2].1["content"], json!({"note": "x"}));
    }

    /// The two ways an answer can be wrong, both refused at the door, neither answering anything.
    ///
    /// An optionId the request never offered, and a requestId that is not pending at all. The second is the
    /// stale-notification case: a tap that arrives after the process restarted, or after the request was
    /// answered elsewhere. It has to fail closed - not resolve to whatever happens to be live now - because
    /// a notification outlives the process that posted it.
    #[test]
    fn an_answer_to_nothing_is_refused_and_answers_nothing() {
        use reev_agent_core::{AgentClient, AgentError, HostRequestFn, NotifyFn};
        #[derive(Default)]
        struct Capture {
            responses: std::sync::Mutex<Vec<(Value, Value)>>,
        }
        impl AgentClient for Capture {
            fn request(&self, _: &str, _: Value) -> Result<Value, AgentError> {
                unreachable!("resolve only responds")
            }
            fn respond(&self, id: &Value, result: Value) {
                self.responses.lock().unwrap().push((id.clone(), result));
            }
            fn respond_error(&self, _: &Value, _: i64, _: &str) {}
            fn set_notification_handler(&self, _: NotifyFn) {}
            fn set_request_handler(&self, _: HostRequestFn) {}
            fn close(&self) {}
        }
        let cap = Arc::new(Capture::default());
        let b = AgentBackend::new(cap.clone());
        let opt = |id: &str, decision: &str| {
            json!({"optionId": id, "kind": id, "name": id, "response": {"decision": decision, "optionId": id}})
        };
        crate::lock_recover(&b.pending).insert(
            "perm-1".to_string(),
            PendingInteraction { protocol_id: json!(7), permission_options: vec![opt("allow_once", "allow"), opt("deny", "deny")] },
        );
        // An option this request never offered: refused, and the request stays answerable.
        let (code, _) = b
            .resolve_interaction(json!({"requestId": "perm-1", "answer": {"optionId": "allow_forever"}}))
            .unwrap_err();
        assert_eq!(code, "proto.invalidPayload");
        assert!(cap.responses.lock().unwrap().is_empty(), "a refused option answers nothing");
        assert!(crate::lock_recover(&b.pending).contains_key("perm-1"), "the request is put back, not dropped");
        // A request id that was never minted: refused, and nothing is answered.
        let (code2, msg2) = b
            .resolve_interaction(json!({"requestId": "perm-404", "answer": {"optionId": "deny"}}))
            .unwrap_err();
        assert_eq!(code2, "fault.session.interactionNotPending");
        assert!(msg2.contains("perm-404"), "the refusal names the id it could not find: {msg2}");
        assert!(cap.responses.lock().unwrap().is_empty(), "a stale id answers nothing");
    }
    #[test]
    fn model_and_workspace_calls() {
        let r = ServiceRegistry::with_defaults();
        let s = call(&r, "createSession", ws()).unwrap();
        let id = s["session"]["sessionId"].clone();
        let m = call(
            &r,
            "setModel",
            with(json!({"sessionId": id, "model": {"providerId":"p","modelId":"m"}})),
        )
        .unwrap();
        assert_eq!(m["settings"]["model"]["current"]["modelId"], "m");
        let i = call(&r, "initializeWorkspace", ws()).unwrap();
        assert_eq!(i["available"], true);
        assert_eq!(i["workspaceKey"], "/w");
        assert_eq!(
            call(&r, "readWorkspacePresentation", ws()).unwrap()["label"],
            "w"
        );
    }
    #[test]
    fn a_model_catalog_reaches_the_snapshot_with_its_reasoning_levels() {
        // The composer reads `settings.model.available[].reasoning.levels`; the
        // hub directory already publishes exactly that shape. This asserts the
        // session snapshot stops dropping it.
        let catalog = json!([{
            "ref": {"providerId": "p1", "modelId": "m1"},
            "label": "M1",
            "providerLabel": "P1",
            "reasoning": {
                "levels": [
                    {"value": "low", "label": "Low"},
                    {"value": "medium", "label": "Medium"},
                    {"value": "high", "label": "High"}
                ],
                "defaultLevel": "high"
            }
        }]);
        //
        // `createSession` is the command that returns this snapshot: its arm
        // ends in `Ok(snap)`. Both catalog tests used to call "newSession",
        // which this service has never had - the dispatch answers it with
        // `fault.service.unknownCommand` - so they panicked on the unwrap
        // before reaching any assertion. The behaviour under test was right and
        // the call was wrong; the assertions are unchanged.
        let mut r = ServiceRegistry::new();
        r.register(Arc::new(ZCodeSessionService::default().with_model_catalog(catalog)));
        let snap = call(&r, "createSession", ws()).unwrap();
        let levels = snap["settings"]["model"]["available"][0]["reasoning"]["levels"]
            .as_array()
            .expect("snapshot carries the model catalog");
        assert_eq!(levels.len(), 3);
        assert_eq!(levels[2]["value"], json!("high"));
    }

    #[test]
    fn a_catalog_source_is_read_per_snapshot_so_an_installed_ruleset_reaches_the_composer() {
        // The directory's ruleset is refreshed at runtime (the hourly rules feed), so the
        // snapshot has to read the catalog when it is built. A value captured at construction
        // keeps answering with the models and levels that existed at startup, and the composer
        // does not see an installed ruleset until the app restarts.
        fn entry(levels: &[(&str, &str)]) -> Value {
            json!({
                "ref": {"providerId": "p1", "modelId": "m1"},
                "label": "M1",
                "providerLabel": "P1",
                "reasoning": {
                    "levels": levels.iter().map(|(v, l)| json!({"value": v, "label": l})).collect::<Vec<_>>(),
                    "defaultLevel": levels.last().map(|(v, _)| *v).unwrap_or("")
                }
            })
        }
        fn level_values(snap: &Value) -> Vec<String> {
            snap["settings"]["model"]["available"][0]["reasoning"]["levels"]
                .as_array()
                .map(|a| a.iter().filter_map(|l| l["value"].as_str().map(String::from)).collect())
                .unwrap_or_default()
        }
        // What the rules feed writes to when it installs a new ruleset.
        let live = Arc::new(Mutex::new(json!([entry(&[("low", "Low")])])));
        let read = live.clone();
        let mut r = ServiceRegistry::new();
        r.register(Arc::new(ZCodeSessionService::default().with_model_catalog_source(Arc::new(
            move || read.lock().unwrap_or_else(|e| e.into_inner()).clone(),
        ))));
        assert_eq!(level_values(&call(&r, "createSession", ws()).unwrap()), vec!["low"]);
        // Installed mid-session, with no restart: the same model now offers a second level.
        *live.lock().unwrap_or_else(|e| e.into_inner()) = json!([entry(&[("low", "Low"), ("high", "High")])]);
        assert_eq!(level_values(&call(&r, "createSession", ws()).unwrap()), vec!["low", "high"]);
    }

    #[test]
    fn without_a_catalog_the_snapshot_carries_no_levels() {
        let mut r = ServiceRegistry::new();
        r.register(Arc::new(ZCodeSessionService::default()));
        // `createSession`, not the "newSession" this pair used to call; see the
        // note in the catalog test above.
        let snap = call(&r, "createSession", ws()).unwrap();
        assert_eq!(snap["settings"]["model"]["available"], json!([]));
        // The level list lives on each model's `reasoning.levels`; the old
        // `thoughtLevel.available` was written for a consumer that never existed.
        assert!(snap["settings"]["thoughtLevel"].get("available").is_none());
    }

}

pub mod client_config;
pub mod feedback;
mod feedback_privacy;
pub mod files;
pub mod git;
pub mod git_checkpoint;
pub mod git_blame_worktree;
pub mod git_conflict;
pub mod gitutil;
pub mod highlight;
pub mod media_preview;
pub mod memory;
pub mod agent_control;
pub mod model_switch;
pub mod onboarding_record;
pub mod review;
pub mod review_write;
pub mod review_write2;
pub mod review_github;
pub mod system;
pub mod terminal;
pub mod terminal_ring;
pub mod watcher;
pub mod vault_secrets;
