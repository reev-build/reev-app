//! RPC conformance fixture generator: dumps per-method request/response JSON
//! for every hub RPC channel backed by reev-services, as fixtures the Dart
//! client tests can load. Run: cargo run -p reev-services --example rpc_fixtures -- <outdir>
//!
//! Each fixture is `<channel>/<method>.json`:
//!   { "schema": "reev-rpc-fixture/1", "channel": "...", "method": "...",
//!     "request": { "params": <array> },
//!     "result": <json> }                                     -- success, or
//!   { ..., "error": { "code": "...", "message": "..." } }    -- deterministic failure.
//! `index.json` documents the wire envelope, the params convention and the
//! error-code mapping (crates/reev-protocol/src/services_settings.rs map_err).
//!
//! Determinism: NoUsageAuth (no network), MockTransport, tempdir SQLite/file
//! stores, and no wall-clock-dependent fields in the emitted results (gen-ui
//! updatedAt never leaves the service: setState returns null and listState
//! projects {path,state} only). Outputs are byte-stable across runs except
//! absolute tempdir paths, replaced with the placeholder "$TMP".

use reev_services::cipher::Cipher;
use reev_services::gen_ui::GenUiStateStore;
use reev_services::highspeed as hs;
use reev_services::host_misc::{Broadcast, ClientScenes, PromptAttachmentTransfer};
use reev_services::http_ureq::UreqClient;
use reev_services::project::ProjectService;
use reev_services::remote_projects::RemoteProjectsService;
use reev_services::rpc::Services;
use reev_services::usage_stats::{NoUsageAuth, UsageStatsService};
use reev_services::{ServiceError, ServiceResult};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const TMP_PLACEHOLDER: &str = "$TMP";

fn map_err(e: &ServiceError) -> (String, String) {
    let code = match e {
        ServiceError::Ui { code, message } => return (code.to_string(), message.clone()),
        ServiceError::Invalid(_) | ServiceError::Json(_) => "proto.invalidPayload".to_string(),
        ServiceError::Project(m) => return (m.clone(), m.clone()),
        ServiceError::Db(_) => "fault.service.db".into(),
        ServiceError::Network(_) => "fault.service.network".into(),
        ServiceError::UnknownMethod(_) => "fault.service.unknownCommand".into(),
        ServiceError::Conflict(_) => "fault.service.conflict".into(),
        ServiceError::NotFound(_) => "fault.service.notFound".into(),
        ServiceError::Decrypt(_) => "fault.credential.decrypt".into(),
        ServiceError::Corrupt(_) => "fault.credential.corrupt".into(),
        ServiceError::Io(_) => "fault.service.io".into(),
    };
    (code, e.to_string())
}

struct FixtureWriter {
    out: PathBuf,
    tmp: PathBuf,
    entries: Mutex<Vec<Value>>,
}
impl FixtureWriter {
    fn write(&self, channel: &str, method: &str, params: Value, r: ServiceResult<Value>) {
        // Scenario variants of the same method get sequence suffixes: <method>.json, <method>-2.json...
        let seq = {
            let e = self.entries.lock().unwrap();
            e.iter().filter(|x| x["channel"] == channel && x["method"] == method).count() + 1
        };
        let file = if seq == 1 { format!("{method}.json") } else { format!("{method}-{seq}.json") };
        let params = self.scrub(params);
        let (mut f, ok) = match r {
            Ok(v) => (
                json!({"channel": channel, "method": method, "request": {"params": params}, "result": self.scrub(v)}),
                true,
            ),
            Err(e) => {
                let (code, message) = map_err(&e);
                (
                    json!({"channel": channel, "method": method, "request": {"params": params},
                           "error": {"code": code, "message": self.scrub_str(&message)}}),
                    false,
                )
            }
        };
        f["schema"] = json!("reev-rpc-fixture/1");
        let dir = self.out.join(channel);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(&file), serde_json::to_string_pretty(&f).unwrap() + "\n").unwrap();
        self.entries
            .lock()
            .unwrap()
            .push(json!({"channel": channel, "method": method, "ok": ok, "path": format!("{channel}/{file}")}));
    }
    fn scrub(&self, v: Value) -> Value {
        let s = serde_json::to_string(&v).unwrap();
        serde_json::from_str(&s.replace(&self.tmp.to_string_lossy().replace('\\', "/"), TMP_PLACEHOLDER)).unwrap()
    }
    fn scrub_str(&self, s: &str) -> String {
        s.replace(&self.tmp.to_string_lossy().replace('\\', "/"), TMP_PLACEHOLDER)
    }
    fn finish_index(&self) {
        let mut entries = self.entries.lock().unwrap().clone();
        entries.sort_by(|a, b| a["path"].as_str().unwrap().cmp(b["path"].as_str().unwrap()));
        let index = json!({
            "schema": "reev-rpc-fixture/1",
            "purpose": "Per-method request/response examples generated from the Rust hub services (reev-services). Load in Dart client tests to pin the wire contract.",
            "pathScheme": "<channel>/<method>.json; scenario variants of the same method append a sequence suffix: <method>-2.json, <method>-3.json... (later variants usually cover state-after-mutation or error paths).",
            "envelope": {
                "call": "Hub RPC over the local socket: one JSON frame per call. `params` is a JSON array of positional arguments (as in each fixture's request.params); an object {\"args\": [...]} is also accepted, and JSON null / a missing field means no arguments.",
                "success": "The handler's return value is delivered as the response payload. Methods that return nothing (JS undefined) yield JSON null - e.g. setting.update, credential.save, gen-ui setState.",
                "error": "Failures surface as {code, message}; codes come from map_err in crates/reev-protocol/src/services_settings.rs and are reproduced per-fixture under error.code.",
                "events": "Some methods also publish (channel, event, payload) to subscribers after a successful mutation: setting.update -> setting.onDidChange(<full settings>); provider-settings mutations -> provider-settings.onDidChange(<method result>) + model-selection.onDidChange(<view>); model-selection.setDefault -> model-selection.onDidChange(<result>); oauth.onDidChangeSession(\"signed-in\"|\"signed-out\") is published by the service itself on every credential persist (handleCallback, pollPendingOAuth, refresh-free relogin), on logout/logoutAll of the ACTIVE session, on 401-driven logout, on expired-JWT invalidation in restoreCachedSessionState and on corrupt-credential recovery; a logout(provider) for a non-active provider publishes nothing; gen-ui setState -> gen-ui.onStateChanged({target, state})."
            },
            "errorCodes": {
                "proto.invalidPayload": "ServiceError::Invalid or a JSON (de)serialization failure",
                "fault.service.db": "SQLite/store failure",
                "fault.service.network": "outbound HTTP failure, or a service configured without its backing store (e.g. gen-ui before enable_gen_ui)",
                "fault.service.unknownCommand": "no handler for channel/method",
                "fault.service.conflict": "state conflict",
                "fault.service.notFound": "missing record",
                "fault.credential.decrypt": "credential decrypt failure",
                "fault.credential.corrupt": "corrupt persisted data",
                "fault.service.io": "filesystem failure",
                "<verbatim code>": "ServiceError::Project surfaces its own code as both code and message (e.g. remote-project.* errors, no_bigmodel_api_key)"
            },
            "placeholders": { "$TMP": "absolute path of the throwaway workspace/state dir used while generating" },
            "notCovered": "client-scenes.list makes a live outbound HTTP call to the configured zcode origin (its fixture captures the unknown-command error path instead); provider-settings.createPersonalProvider mints a random providerId, so only its validation error is captured. Channels backed by other lanes (zcode-session, search, jobs, plugin-management, runtime, preview, extensions, task-groups, cloud-content, coding-plan-subscription, pairing) are out of scope for this crate's fixtures.",
            "determinism": "NoUsageAuth (no network); MockTransport; tempdir stores; no wall-clock fields in emitted results. Regenerating reproduces byte-identical files.",
            "fixtures": entries,
        });
        fs::write(self.out.join("index.json"), serde_json::to_string_pretty(&index).unwrap() + "\n").unwrap();
    }
}

/// In-memory gen-ui store: scope-key -> {path -> record}.
#[derive(Default)]
struct MemStore {
    m: Mutex<HashMap<String, HashMap<String, Value>>>,
}
impl GenUiStateStore for MemStore {
    fn list_records(&self, scope_key: &str) -> ServiceResult<Vec<Value>> {
        Ok(self.m.lock().unwrap().get(scope_key).map(|h| h.values().cloned().collect()).unwrap_or_default())
    }
    fn read_record(&self, scope_key: &str, path: &str) -> ServiceResult<Option<Value>> {
        Ok(self.m.lock().unwrap().get(scope_key).and_then(|h| h.get(path).cloned()))
    }
    fn write_record(&self, scope_key: &str, target: &Value, state: &Value, updated_at: f64) -> ServiceResult<()> {
        let path = target.get("path").and_then(Value::as_str).unwrap_or_default().to_string();
        self.m
            .lock()
            .unwrap()
            .entry(scope_key.to_string())
            .or_default()
            .insert(path.clone(), json!({"path": path, "target": target, "state": state, "updatedAt": updated_at}));
        Ok(())
    }
    fn retain_records(&self, scope_key: &str, keep_paths: &[String]) -> ServiceResult<()> {
        if let Some(h) = self.m.lock().unwrap().get_mut(scope_key) {
            h.retain(|p, _| keep_paths.contains(p));
        }
        Ok(())
    }
}

fn args(params: &Value) -> Vec<Value> {
    params.as_array().cloned().unwrap_or_default()
}

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("usage: rpc_fixtures <outdir>"));
    let tmp = std::env::temp_dir().join(format!("reev-fixtures-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let _ = fs::remove_dir_all(&out);
    fs::create_dir_all(&out).unwrap();
    let w = FixtureWriter { out: out.clone(), tmp: tmp.clone(), entries: Mutex::new(vec![]) };

    // ---- Services channels: setting / credential / provider-settings / model-selection / oauth / gen-ui ----
    let mut svcs = Services::open(&tmp.join("hub-state"), Cipher::from_secret("fixture secret"), vec![]);
    svcs.enable_gen_ui(Arc::new(MemStore::default()));

    let scope = json!({"workspacePath": "/ws/demo", "sessionId": "s1"});
    let target = json!({"workspacePath": "/ws/demo", "sessionId": "s1", "path": "/ws/demo/.zcode/gen-ui/counter.html"});
    let svc_methods: Vec<(&str, &str, Value)> = vec![
        ("setting", "get", json!([])),
        ("setting", "update", json!([{"general": {"theme": "dark"}}])),
        ("credential", "save", json!(["fixture/demo", "demo-secret"])),
        ("credential", "load", json!(["fixture/demo"])),
        ("credential", "load", json!(["fixture/missing"])),
        ("credential", "delete", json!(["fixture/demo"])),
        ("provider-settings", "getView", json!([])),
        ("provider-settings", "refresh", json!([])),
        // createPersonalProvider generates a random providerId (rand::random), so only its
        // deterministic validation error is captured; reorder runs on the empty store.
        ("provider-settings", "createPersonalProvider", json!([{"initialConfig": 42}])),
        ("provider-settings", "reorderPersonalProviders", json!([[]])),
        ("model-selection", "getView", json!([])),
        ("model-selection", "setDefault", json!([null])),
        ("oauth", "getProviders", json!([])),
        ("oauth", "getActiveProvider", json!([])),
        ("oauth", "restoreCachedSession", json!([])),
        ("oauth", "restoreCachedSessionState", json!([])),
        ("oauth", "startOAuth", json!(["unknown-provider"])),
        // d46: an unknown state is an error, not a silent null
        ("oauth", "handleCallback", json!(["zcode://oauth/callback?state=nope&code=abc"])),
        ("oauth", "refreshToken", json!([])),
        ("oauth", "pollPendingOAuth", json!([])),
        ("oauth", "cancelPending", json!([])),
        ("oauth", "logout", json!([])),
        ("oauth", "logout", json!(["zai"])),
        ("oauth", "logoutAll", json!([])),
        ("gen-ui", "listState", json!([scope])),
        ("gen-ui", "setState", json!([{"target": target, "state": {"modelContent": {"count": 1}, "privateContent": null}}])),
        ("gen-ui", "getState", json!([target])),
        ("gen-ui", "listState", json!([scope])),
        ("gen-ui", "setState", json!([{"target": target, "state": {"modelContent": {"count": 1}, "privateContent": 5}}])),
        ("gen-ui", "getState", json!([{"workspacePath": "", "sessionId": "s1", "path": "x"}])),
    ];
    for (channel, method, params) in &svc_methods {
        let r = svcs.call(channel, method, &args(params));
        w.write(channel, method, params.clone(), r);
    }

    // ---- project ----
    let proj = ProjectService::open(&tmp.join("project.sqlite"), tmp.join("workspace"), None).unwrap();
    let project_methods: Vec<(&str, Value)> = vec![
        ("readProjects", json!([])),
        ("readTree", json!([])),
        ("readDirectory", json!([])),
        ("saveProject", json!([{"title": "Demo project"}])),
        ("prepareSession", json!([{"projectId": "p-missing"}])),
        ("moveTask", json!([{"taskId": "t1", "targetProjectId": "p1"}])),
    ];
    for (method, params) in &project_methods {
        let r = proj.call(method, &args(params));
        w.write("project", method, params.clone(), r);
    }

    // ---- remote-projects ----
    let rp = RemoteProjectsService::open(&tmp.join("remote.sqlite"), false).unwrap();
    let noop = || {};
    let rp_methods: Vec<(&str, Value)> = vec![
        ("readDirectory", json!([])),
        ("saveHost", json!([{"name": "office-box", "baseUrl": "https://hub.example.com", "token": "tok"}])),
        ("connectHost", json!(["host-missing"])),
        ("addEntry", json!([{"hostId": "h1", "directory": "/srv/demo"}])),
    ];
    for (method, params) in &rp_methods {
        let r = rp.call(method, &args(params), &noop);
        w.write(reev_services::remote_projects::CHANNEL, method, params.clone(), r);
    }

    // ---- usage-stats (NoUsageAuth: deterministic entitlement errors, no network) ----
    let http: Arc<UreqClient> = Arc::new(UreqClient::new());
    let usage = UsageStatsService::new(http.clone(), Arc::new(NoUsageAuth), HashMap::new());
    for method in ["getSnapshot", "getCodingPlanUsageSnapshot", "getCodingPlanRegularTps"] {
        let r = usage.call(method, &[]);
        w.write("usage-stats", method, json!([]), r);
    }

    // ---- highspeed-card (mock transport, deterministic) ----
    let hsvc = hs::HighspeedCardService::new(hs::HighspeedOptions {
        transport: Arc::new(hs::MockTransport::new("hit").with_clock(Box::new(|| 1_700_000_000_000))),
        now: Box::new(|| 1_700_000_000_000),
        ..Default::default()
    });
    let hs_methods: Vec<(&str, Value)> = vec![
        ("getSnapshot", json!([])),
        ("prepareTurn", json!([{"taskId": "t1", "providerId": "account:zai-individual-coding-plan", "model": "glm-x", "reasoningLevel": "high"}])),
        ("getSnapshot", json!([])),
        ("invalidateCard", json!(["card-1"])),
        ("healthy", json!([])),
    ];
    for (method, params) in &hs_methods {
        let r = hsvc.call(method, &args(params));
        w.write(hs::CHANNEL, method, params.clone(), r);
    }

    // ---- prompt-attachment-transfer ----
    let pic = tmp.join("pic.png");
    fs::write(&pic, b"\x89PNG fixture").unwrap();
    let pat = PromptAttachmentTransfer;
    let pat_methods: Vec<(&str, Value)> = vec![
        ("stage", json!([{"operationId": "op1", "sessionId": "s1", "localPath": pic.to_string_lossy(), "workspacePath": "$TMP/ws", "fileName": "pic.png", "mime": "image/png"}])),
        ("stage", json!([{}])),
        ("adopt", json!(["op1"])),
        ("cancel", json!(["op1"])),
        ("cleanup", json!([{"sessionId": "s1"}])),
    ];
    for (method, params) in &pat_methods {
        let r = pat.call(method, &args(params));
        w.write("prompt-attachment-transfer", method, params.clone(), r);
    }

    // ---- client-scenes (list does an outbound HTTP call; only the deterministic unknown-command path) ----
    let scenes = ClientScenes::new(http.clone(), HashMap::new());
    let r = scenes.call("bogus-command", &[]);
    w.write("client-scenes", "list", json!([]), r);

    // ---- broadcast ----
    let bc = Broadcast::default();
    let emit = |_ch: &str, _ev: &str, _p: Value| {};
    let bc_methods: Vec<(&str, Value)> = vec![
        ("send", json!([{"channel": "chat", "event": "hello", "payload": {"text": "hi"}}])),
        ("acquireClaim", json!([{"channel": "chat", "ownerId": "hub-1"}])),
        ("tryClaim", json!([{"channel": "chat", "ownerId": "hub-2"}])),
        ("commitClaim", json!([{"channel": "chat", "ownerId": "hub-1"}])),
        ("releaseClaim", json!([{"channel": "chat", "ownerId": "hub-1"}])),
    ];
    for (method, params) in &bc_methods {
        let r = bc.call(method, &args(params), &emit);
        w.write("broadcast", method, params.clone(), r);
    }

    w.finish_index();
    println!("wrote {} fixtures + index.json to {}", w.entries.lock().unwrap().len(), out.display());
    let _ = fs::remove_dir_all(&tmp);
}
