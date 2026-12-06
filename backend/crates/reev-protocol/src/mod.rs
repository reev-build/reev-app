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
pub type EventSink = Arc<dyn Fn(&str, &str, Value) + Send + Sync>;
pub const HOST_EVENT: &str = "host/event";

/// One original service channel.
pub trait Service: Send + Sync {
    /// Called once by the hub before serving; services that push keep the sink.
    fn set_event_sink(&self, _sink: EventSink) {}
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
        // This is the crate-root registry, and no production host builds it: the hub
        // (`build_registry_shared`) and the Android host both take
        // `services::ServiceRegistry`, which registers its own `ZCodeSessionService` and is
        // where the hub swaps in an agent-backed one. So this instance serves
        // `with_defaults()` callers here, which today means this module's tests. It is not a
        // duplicate to delete. Both implementations read the catalog through the same
        // `ModelCatalogSource`, so neither can drift from the other on what the composer is
        // offered.
        r.register(Arc::new(ZCodeSessionService::default()));
        r.register(Arc::new(files::FileService::new()));
        r.register(Arc::new(git::GitService::new()));
        r.register(Arc::new(terminal::TerminalService::new()));
        r.register(Arc::new(watcher::WatcherService::new()));
        r
    }
    pub fn set_event_sink(&self, sink: EventSink) {
        for s in self.by_channel.values() {
            s.set_event_sink(sink.clone());
        }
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
    /// Model catalog source, the same one `services::ZCodeSessionService` reads,
    /// so the two implementations of this channel cannot disagree about what the
    /// composer is offered or about when it is read. `None` keeps the previous
    /// behaviour: no available models and therefore no reasoning levels.
    catalog: Option<reev_services::rpc::ModelCatalogSource>,
}
impl ZCodeSessionService {
    /// Supply a fixed model catalog once, at construction. Entries are the hub
    /// directory's own shape (`ProviderDirectory::catalog`), so a reasoning
    /// level has one spelling on the wire rather than two.
    pub fn with_model_catalog(self, catalog: Value) -> Self {
        self.with_model_catalog_source(Arc::new(move || catalog.clone()))
    }

    /// Supply the catalog source, read every time a snapshot is built.
    pub fn with_model_catalog_source(mut self, source: reev_services::rpc::ModelCatalogSource) -> Self {
        self.catalog = Some(source);
        self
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
            "resumeSession",
            "listSessions",
            "readSession",
            "readSessionMessages",
            "readSessionEvents",
            "promoteDeferredDraftSession",
            "closeSession",
            "closeDeferredDraftSession",
            "setModel",
            "setThoughtLevel",
            "setMode",
            "respondProviderRuntimeHeaders",
        ]
    }

    fn call(&self, cmd: &str, p: Value) -> SvcResult {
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
        // zcode-session (16) + file, git, terminal, file-watcher channels.
        assert_eq!(methods.len(), 60);
        for m in [
            "host/file/readdir",
            "host/git/getRepositorySummary",
            "host/terminal/create",
            "host/file-watcher/watch",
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
        let mut r = ServiceRegistry::new();
        r.register(Arc::new(ZCodeSessionService::default().with_model_catalog(catalog)));
        let snap = call(&r, "newSession", with(json!({"sessionId": "s1"})))
            .unwrap()
            .unwrap();
        let levels = snap["settings"]["model"]["available"][0]["reasoning"]["levels"]
            .as_array()
            .expect("snapshot carries the model catalog");
        assert_eq!(levels.len(), 3);
        assert_eq!(levels[2]["value"], json!("high"));
    }

    #[test]
    fn without_a_catalog_the_snapshot_carries_no_levels() {
        let mut r = ServiceRegistry::new();
        r.register(Arc::new(ZCodeSessionService::default()));
        let snap = call(&r, "newSession", with(json!({"sessionId": "s1"})))
            .unwrap()
            .unwrap();
        assert_eq!(snap["settings"]["model"]["available"], json!([]));
        // The level list lives on each model's `reasoning.levels`; the old
        // `thoughtLevel.available` was written for a consumer that never existed.
        assert!(snap["settings"]["thoughtLevel"].get("available").is_none());
    }

}

pub mod files;
pub mod git;
pub mod gitutil;
pub mod terminal;
pub mod watcher;
