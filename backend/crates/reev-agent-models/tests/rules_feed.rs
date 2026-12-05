//! Live ruleset feed: the client-configs release becomes the active rules, the bundled snapshot stays the
//! fallback, and nothing about a failed or malformed fetch may change the rules in force.
use reev_agent_models::builtin_release::{HttpFail, ReleaseHttp};
use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::rules_feed::{apply_release, refresh_once};
use reev_agent_models::types::ApiType;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::Instant;

struct Fake { routes: HashMap<String, Result<Vec<u8>, HttpFail>>, seen: Mutex<Vec<String>> }
impl ReleaseHttp for Fake {
    fn get(&self, url: &str, _d: Instant, _c: &AtomicBool, _m: usize) -> Result<Vec<u8>, HttpFail> {
        self.seen.lock().unwrap().push(url.to_string());
        self.routes.iter().find(|(k, _)| url.starts_with(k.as_str())).map(|(_, v)| v.clone()).unwrap_or(Err(HttpFail::Status(404)))
    }
}
fn fake(cfg: Result<Value, HttpFail>, cdn: Option<Result<Vec<u8>, HttpFail>>) -> Fake {
    let mut routes = HashMap::new();
    routes.insert("https://api.example.com/api/v1/client/configs".to_string(), cfg.map(|v| v.to_string().into_bytes()));
    if let Some(c) = cdn { routes.insert("https://cdn.example.com/".to_string(), c); }
    Fake { routes, seen: Mutex::new(vec![]) }
}
fn cfg(url: Value) -> Value { json!({"code":0,"data":{"configs":{"builtin_provider_config_json":url}}}) }
/// A release whose modelRules give the model a context window: `window` is what the rules will resolve to.
fn release(revision: i64, window: u64) -> Value {
    json!({"schemaVersion":1,"revision":revision,"config":{
        "providerConfigRules":{"templateRules":[],"providerRules":[]},
        "modelConfigRules":{
            "modelRules":[{"modelMatch":".*feed-test.*","config":{"properties":{"contextWindow":window}}}],
            "modelApiRules":[],"providerSiteRules":[],"templateModelRules":[],"builtinProviderModelRules":[]}}})
}
fn window(dir: &ProviderDirectory) -> Option<u64> {
    dir.rules().resolve("feed-test", ApiType::OpenAiChat, "https://x.example/v1").ok().map(|r| r.info.context_window)
}

#[test]
fn a_newer_revision_becomes_the_active_rules_and_an_older_one_is_ignored() {
    let dir = ProviderDirectory::fixed(vec![], None);
    let bundled = window(&dir);
    assert_eq!(apply_release(&dir, &release(7, 4242)).unwrap(), 7);
    assert_eq!(window(&dir), Some(4242), "the fetched ruleset is in force");
    assert_ne!(window(&dir), bundled, "and it is not the bundled answer");
    assert_eq!(dir.release_rules_info()["revision"], json!(7));
    assert!(dir.release_rules_info()["fetchedAtMs"].as_u64().unwrap() > 0);
    // A stale answer from the CDN must not roll the rules back.
    assert_eq!(apply_release(&dir, &release(3, 111)).unwrap(), 7);
    assert_eq!(window(&dir), Some(4242), "still the newer ruleset");
}

#[test]
fn a_failed_fetch_keeps_the_rules_in_force() {
    let dir = ProviderDirectory::fixed(vec![], None);
    apply_release(&dir, &release(7, 4242)).unwrap();
    let f = fake(Err(HttpFail::Status(500)), None);
    assert!(refresh_once(&dir, &f, "https://api.example.com", "1.2.3", "android").is_err());
    assert_eq!(window(&dir), Some(4242), "a failed fetch changes nothing");
    assert_eq!(dir.release_rules_info()["revision"], json!(7));
    // A failed CDN stage is the same: nothing changes.
    let f = fake(Ok(cfg(json!("https://cdn.example.com/r.json"))), Some(Err(HttpFail::Status(502))));
    assert!(refresh_once(&dir, &f, "https://api.example.com", "1.2.3", "android").is_err());
    assert_eq!(window(&dir), Some(4242));
}

#[test]
fn a_malformed_payload_is_rejected_rather_than_replacing_good_rules() {
    let dir = ProviderDirectory::fixed(vec![], None);
    apply_release(&dir, &release(7, 4242)).unwrap();
    let mut bad = release(9, 999);
    bad["config"]["modelConfigRules"] = json!({"modelRules": []}); // no modelApiRules: schema rejects it
    let e = apply_release(&dir, &bad).unwrap_err();
    assert!(e.contains("modelApiRules"), "{e}");
    assert_eq!(window(&dir), Some(4242), "good rules stay in force");
    assert_eq!(dir.release_rules_info()["revision"], json!(7), "and so does the revision");
    // A release with no ruleset at all is refused the same way.
    let mut none = release(10, 1);
    none["config"]["modelConfigRules"] = Value::Null;
    assert!(apply_release(&dir, &none).unwrap_err().contains("modelConfigRules"));
    assert_eq!(window(&dir), Some(4242));
}

#[test]
fn a_client_config_with_no_release_leaves_the_rules_alone() {
    let dir = ProviderDirectory::fixed(vec![], None);
    let f = fake(Ok(json!({"code":0,"data":{"configs":{}}})), None);
    assert_eq!(refresh_once(&dir, &f, "https://api.example.com", "1.2.3", "android").unwrap(), None);
    assert_eq!(dir.release_rules_info()["revision"], json!(0), "bundled rules only");
    assert_eq!(f.seen.lock().unwrap().len(), 1, "no CDN request when the key is absent");
}
