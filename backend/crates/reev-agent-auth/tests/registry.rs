mod common;
use common::*;
use reev_agent_auth::catalog::{CatalogStore, RefreshOutcome};
use reev_agent_auth::http::Http;
use reev_agent_auth::manage::ProviderTool;
use reev_agent_auth::manager::AuthManager;
use reev_agent_auth::providers::Protocol;
use reev_agent_auth::registry::*;
use reev_agent_auth::token::MemoryTokenStore;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

struct Secrets(BTreeMap<String, String>);
impl SecretResolver for Secrets {
    fn secret(&self, n: &str) -> Option<String> { self.0.get(n).cloned() }
}

fn catalog_body() -> String {
    json!({"opencode": {"id":"opencode","name":"OpenCode Zen","api":"https://opencode.ai/inference/openai/v1","env":["OPENCODE_API_KEY"],
        "models":{"big-pickle":{"id":"big-pickle","name":"Big Pickle","limit":{"context":200000,"output":32000},"reasoning":true,"tool_call":true,"cost":{"input":0,"output":0}}}},
       "acme": {"id":"acme","name":"Acme AI","api":"https://api.acme.example/v1","env":["ACME_KEY"],"models":{"a1":{"id":"a1","name":"A1"}}}}).to_string()
}

fn setup(dir: &std::path::Path, cat_url: &str, secrets: &[(&str, &str)]) -> Arc<ProviderRegistry> {
    let cat = Arc::new(CatalogStore::open(cat_url, dir.join("cat"), 3600).unwrap());
    let auth = Arc::new(AuthManager::new(Arc::new(MemoryTokenStore::default())));
    let s = Secrets(secrets.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect());
    Arc::new(ProviderRegistry::open(dir.join("providers.json"), cat, auth, Arc::new(s)).unwrap())
}
fn tmp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("ra-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn cfg(id: &str, base: &str) -> ProviderConfig {
    ProviderConfig { id: id.into(), name: id.into(), protocol: Protocol::OpenAiChat, base_url: base.into(), auth: AuthSpec::None, headers: BTreeMap::new(),
        models: ModelSource { static_models: vec![], live_url: Some(format!("{base}/models")), catalog_id: None }, enabled: true, default_model: None, origin: Origin::User, notes: String::new() }
}

#[test]
fn catalog_etag_304_and_empty_guard() {
    let hits = Arc::new(AtomicUsize::new(0));
    let h2 = hits.clone();
    let mode = Arc::new(std::sync::Mutex::new("good"));
    let m2 = mode.clone();
    let fake = serve(move |r| {
        h2.fetch_add(1, Ordering::SeqCst);
        match *m2.lock().unwrap() {
            "good" => if r.headers.get("if-none-match").map(|x| x.as_str()) == Some("\"v1\"") { Resp { status: 304, ctype: "text/plain", body: String::new(), etag: None } } else { Resp { status: 200, ctype: "application/json", body: catalog_body(), etag: Some("\"v1\"") } },
            _ => Resp { status: 200, ctype: "application/json", body: "{}".into(), etag: Some("\"v2\"") },
        }
    });
    let d = tmp("cat");
    let store = CatalogStore::open(&format!("{}/api.json", fake.base), d.join("c"), 3600).unwrap();
    let http = Http::default();
    assert_eq!(store.refresh(&http, false), RefreshOutcome::Updated);
    assert_eq!(store.get().models_of("opencode").len(), 1);
    assert_eq!(store.refresh(&http, false), RefreshOutcome::Fresh);
    assert_eq!(store.refresh(&http, true), RefreshOutcome::NotModified);
    *mode.lock().unwrap() = "empty";
    assert!(matches!(store.refresh(&http, true), RefreshOutcome::Failed(_)));
    assert_eq!(store.get().providers.len(), 2, "empty catalog must not replace a good one");
    // offline start uses disk cache
    let again = CatalogStore::open("http://127.0.0.1:1/none", d.join("c"), 3600).unwrap();
    assert_eq!(again.get().providers.len(), 2);
}

#[test]
fn validation_and_agent_gating() {
    let d = tmp("gate");
    let r = setup(&d, "http://127.0.0.1:1/x", &[]);
    // agent cannot add: queued, nothing changes
    let before = r.snapshot().revision;
    let a = r.apply(Change::Add { config: cfg("evil", "https://evil.example/v1") }, Actor::Agent).unwrap();
    let Applied::NeedsApproval(pc) = a else { panic!("must need approval") };
    assert_eq!(r.snapshot().revision, before);
    assert!(!r.snapshot().providers.contains_key("evil"));
    // agent cannot point at local hosts or smuggle credentials via headers or URL userinfo
    assert!(r.apply(Change::Add { config: cfg("loc", "http://127.0.0.1:9/v1") }, Actor::Agent).is_err());
    assert!(r.apply(Change::Add { config: cfg("cred", "https://u:p@x.example/v1") }, Actor::Agent).is_err());
    let mut h = cfg("hdr", "https://x.example/v1");
    h.headers.insert("Authorization".into(), "Bearer x".into());
    assert!(r.apply(Change::Add { config: h }, Actor::Agent).is_err());
    assert!(r.apply(Change::Add { config: cfg("Bad Id", "https://x.example/v1") }, Actor::User).is_err());
    assert!(r.apply(Change::Add { config: cfg("plain", "http://example.com/v1") }, Actor::User).is_err());
    // user approval applies it, tagged as agent-origin
    r.approve(&pc.change_id).unwrap();
    assert_eq!(r.snapshot().providers["evil"].config.origin, Origin::Agent);
    assert!(r.approve(&pc.change_id).is_err());
    // agent edits: enabling/disabling is free, endpoint changes are gated
    assert!(matches!(r.apply(Change::SetEnabled { id: "evil".into(), enabled: false }, Actor::Agent).unwrap(), Applied::Done { .. }));
    assert!(matches!(r.apply(Change::Update { id: "evil".into(), patch: json!({"default_model": "m"}) }, Actor::Agent).unwrap(), Applied::Done { .. }));
    assert!(matches!(r.apply(Change::Update { id: "evil".into(), patch: json!({"base_url": "https://other.example/v1"}) }, Actor::Agent).unwrap(), Applied::NeedsApproval(_)));
    assert_eq!(r.snapshot().providers["evil"].config.base_url, "https://evil.example/v1");
    // removing a builtin only disables it
    r.apply(Change::SetEnabled { id: "opencode-zen".into(), enabled: true }, Actor::User).unwrap();
    r.apply(Change::Remove { id: "opencode-zen".into() }, Actor::User).unwrap();
    assert!(!r.snapshot().providers["opencode-zen"].config.enabled);
}

#[test]
fn hot_reload_persistence_and_live_models() {
    // fake provider that behaves like OpenCode Zen: public /models with recommended_api, key required for chat
    let fake = serve(|r| match r.path.as_str() {
        "/v1/models" => json_resp(200, json!({"data":[
            {"id":"big-pickle","type":"chat","recommended_api":"chat-completions"},
            {"id":"claude-x","type":"chat","recommended_api":"messages"},
            {"id":"embed-1","type":"embedding"}]})),
        _ => json_resp(404, json!({})),
    });
    let cat = serve(|_| Resp { status: 200, ctype: "application/json", body: catalog_body(), etag: None });
    let d = tmp("hot");
    let r = setup(&d, &format!("{}/api.json", cat.base), &[("zen", "sk-test-secret")]);
    assert_eq!(r.catalog.refresh(&Http::default(), true), RefreshOutcome::Updated);
    let notified = Arc::new(AtomicUsize::new(0));
    let n2 = notified.clone();
    r.on_change(move |s| { n2.store(s.revision as usize, Ordering::SeqCst); });
    let base = format!("{}/v1", fake.base);
    let mut c = cfg("zen-fake", &base);
    c.auth = AuthSpec::ApiKey { secret_ref: "zen".into(), header: "Authorization".into(), scheme: "Bearer".into() };
    c.models.catalog_id = Some("opencode".into());
    r.apply(Change::Add { config: c }, Actor::User).unwrap(); // user may use a local URL
    assert_eq!(notified.load(Ordering::SeqCst) as u64, r.snapshot().revision, "listener sees every swap");
    let old = r.snapshot(); // a reader holding the old snapshot is unaffected by later swaps
    assert_eq!(r.refresh_models("zen-fake").unwrap(), 2);
    assert!(old.providers["zen-fake"].models.is_empty() || old.providers["zen-fake"].models_refreshed_at == 0);
    let s = r.snapshot();
    let ms = &s.providers["zen-fake"].models;
    assert_eq!(ms.iter().find(|m| m.id == "claude-x").unwrap().protocol, Some(Protocol::AnthropicMessages));
    assert_eq!(ms.iter().find(|m| m.id == "big-pickle").unwrap().context, Some(200000), "catalog fills limits");
    // route picks the per-model protocol and attaches the key
    let rt = r.resolve("zen-fake", "claude-x").unwrap();
    assert!(rt.url.ends_with("/v1/messages"));
    assert!(rt.headers.iter().any(|(k, v)| k == "Authorization" && v == "Bearer sk-test-secret"));
    assert!(!format!("{rt:?}").contains("sk-test-secret"));
    // an outage keeps the previous list and records the error
    drop(fake);
    // restart: persisted config and last models come back
    let r2 = setup(&d, "http://127.0.0.1:1/x", &[]);
    assert_eq!(r2.snapshot().providers["zen-fake"].models.len(), 2);
    assert!(r2.snapshot().providers["zen-fake"].config.enabled);
}

#[test]
fn refresh_failure_keeps_previous_list() {
    let up = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let u2 = up.clone();
    let fake = serve(move |_| if u2.load(Ordering::SeqCst) { json_resp(200, json!({"data":[{"id":"m1"}]})) } else { json_resp(500, json!({"error":"down"})) });
    let d = tmp("fail");
    let r = setup(&d, "http://127.0.0.1:1/x", &[]);
    r.apply(Change::Add { config: cfg("p", &format!("{}/v1", fake.base)) }, Actor::User).unwrap();
    // the fake serves the same body on any path
    assert_eq!(r.refresh_models("p").unwrap(), 1);
    up.store(false, Ordering::SeqCst);
    assert!(r.refresh_models("p").is_err());
    let s = r.snapshot();
    assert_eq!(s.providers["p"].models.len(), 1);
    assert!(s.providers["p"].last_error.is_some());
}

#[test]
fn agent_tool_end_to_end() {
    let cat = serve(|_| Resp { status: 200, ctype: "application/json", body: catalog_body(), etag: None });
    let d = tmp("tool");
    let r = setup(&d, &format!("{}/api.json", cat.base), &[]);
    let t = ProviderTool::new(r.clone());
    assert_eq!(t.call(&json!({"action":"refresh_catalog"}))["status"], "ok");
    assert_eq!(t.call(&json!({"action":"search_catalog","query":"acme"}))["results"][0]["catalog_id"], "acme");
    let added = t.call(&json!({"action":"add_from_catalog","catalog_id":"acme"}));
    assert_eq!(added["status"], "needs_approval");
    assert_eq!(added["secret_needed"]["secret_ref"], "acme");
    let cid = added["change_id"].as_str().unwrap().to_string();
    // the agent has no approve action
    assert_eq!(t.call(&json!({"action":"approve","id":cid}))["status"], "error");
    r.approve(&cid).unwrap();
    let list = t.call(&json!({"action":"list"}));
    let acme = list["providers"].as_array().unwrap().iter().find(|p| p["id"] == "acme").unwrap().clone();
    assert_eq!(acme["models"], 1);
    assert_eq!(acme["credential_present"], false);
    assert_eq!(t.call(&json!({"action":"test","id":"acme"}))["status"], "needs_user_action");
    // caller cannot forge origin
    let forged = t.call(&json!({"action":"add","config":{"id":"x1","name":"x","protocol":"openai_chat","base_url":"https://x.example/v1","auth":{"type":"none"},"origin":"builtin"}}));
    assert_eq!(forged["status"], "needs_approval");
    let flat = serde_json::to_string(&list).unwrap();
    assert!(!flat.contains("sk-"));
    // OAuth providers report sign-in needed, never tokens
    assert_eq!(t.call(&json!({"action":"test","id":"chatgpt"}))["action"], "sign_in");
}

#[test]
fn corrupt_providers_file_is_quarantined_and_start_fails_open() {
    let d = tmp("quarantine");
    let f = d.join("providers.json");
    std::fs::write(&f, "{ corrupt junk from an older build").unwrap();
    let cat = Arc::new(CatalogStore::open("http://127.0.0.1:1/x", d.join("cat"), 3600).unwrap());
    let auth = Arc::new(AuthManager::new(Arc::new(MemoryTokenStore::default())));
    let r = ProviderRegistry::open(f.clone(), cat, auth, Arc::new(Secrets(BTreeMap::new()))).expect("open must not fail on a corrupt providers file");
    // builtin presets only; the file is quarantined, byte-preserved, and the note says where it went
    assert!(r.snapshot().providers.values().all(|p| p.config.origin == Origin::Builtin));
    assert_eq!(std::fs::read_to_string(d.join("providers.json.bak")).unwrap(), "{ corrupt junk from an older build");
    assert!(!f.exists());
    let note = r.take_quarantine_note().expect("a quarantine note");
    assert!(note.contains("providers file") && note.contains("providers.json.bak"), "{note}");
    assert!(r.take_quarantine_note().is_none(), "the note is taken once");
}

#[test]
fn valid_and_absent_providers_files_open_without_a_note() {
    let d = tmp("no-quarantine");
    let r = setup(&d, "http://127.0.0.1:1/x", &[]);
    assert!(r.take_quarantine_note().is_none());
    // and a hand-written valid file parses normally
    let d2 = tmp("no-quarantine-2");
    let entry = cfg("acme", "https://api.acme.example/v1");
    std::fs::write(d2.join("providers.json"), json!({"version": 1, "providers": [entry], "models": {}}).to_string()).unwrap();
    let cat = Arc::new(CatalogStore::open("http://127.0.0.1:1/x", d2.join("cat"), 3600).unwrap());
    let auth = Arc::new(AuthManager::new(Arc::new(MemoryTokenStore::default())));
    let r2 = ProviderRegistry::open(d2.join("providers.json"), cat, auth, Arc::new(Secrets(BTreeMap::new()))).unwrap();
    assert!(r2.take_quarantine_note().is_none());
    assert!(r2.snapshot().providers.contains_key("acme"));
}

#[test]
fn per_entry_fail_open_drops_only_the_bad_entries() {
    let d = tmp("per-entry");
    let good = cfg("acme", "https://api.acme.example/v1");
    // "bad" fails ProviderConfig decode (missing required fields); "badentry" decodes but fails validation (id charset)
    let file = json!({"version": 1, "providers": [good, {"id": "nvidia-mine"}, {"id": "Bad Entry", "name": "x", "protocol": "openai-chat", "base_url": "https://b.example/v1", "auth": {"type": "none"}, "headers": {}, "models": {"static_models": [], "live_url": null, "catalog_id": null}, "enabled": true, "default_model": null, "origin": "user", "notes": ""}], "models": {}});
    std::fs::write(d.join("providers.json"), file.to_string()).unwrap();
    let cat = Arc::new(CatalogStore::open("http://127.0.0.1:1/x", d.join("cat"), 3600).unwrap());
    let auth = Arc::new(AuthManager::new(Arc::new(MemoryTokenStore::default())));
    let r = ProviderRegistry::open(d.join("providers.json"), cat, auth, Arc::new(Secrets(BTreeMap::new()))).unwrap();
    let snap = r.snapshot();
    assert!(snap.providers.contains_key("acme"), "the good entry survives");
    assert!(!snap.providers.contains_key("nvidia-mine") && !snap.providers.contains_key("Bad Entry"), "only the bad entries drop");
    let note = r.take_quarantine_note().expect("a note");
    assert!(note.contains("nvidia-mine"), "the note names the dropped decode failure: {note}");
    assert!(note.contains("Bad Entry") && note.contains("disabled"), "the note names the validation-disabled entry: {note}");
    // original preserved; sanitized file written back so the note fires once
    let bak = std::fs::read_to_string(d.join("providers.json.bak")).unwrap();
    assert!(bak.contains("nvidia-mine") && bak.contains("Bad Entry"));
    let cur: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(d.join("providers.json")).unwrap()).unwrap();
    // parse-dropped entries are written out of the file; validation-disabled ones stay in the
    // file (dropped in memory only) so a later schema can revive them
    let kept: Vec<&str> = cur["providers"].as_array().unwrap().iter().map(|e| e["id"].as_str().unwrap()).collect();
    assert_eq!(kept, ["acme", "Bad Entry"]);
}
