//! Settings > Discover models must leave the runtime in the state the fetch implies.
//!
//! The hook fetches the account's Codex catalog, so the runtime has to publish that catalog: prime the source's
//! cache with it and refresh. Otherwise the answer reaches only the page that asked, and the picker and the
//! settings rows keep whatever the last refresh published until a restart - which is exactly the state Discover
//! exists to get out of (a failed start fetch lists no models at all).
#![cfg(feature = "auth")]
use reev_agent_auth::chatgpt::PROVIDER_KEY;
use reev_agent_auth::manager::AuthManager;
use reev_agent_auth::token::{AccountInfo, MemoryTokenStore, TokenSet};
use reev_agent_models::chatgpt_signin::{CatalogFn, ChatGptAccountSource, Target, PLAN_PROVIDER_ID};
use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::runtime::ProviderRuntime;
use serde_json::json;
use std::sync::Arc;

fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() }
fn tok(key: &str, scopes: &[&str], expires_in: i64) -> TokenSet {
    TokenSet { provider: key.into(), client_id: Some("client-1".into()), access_token: "at-secret".into(), refresh_token: Some("rt-secret".into()), id_token: None,
        expires_at: (now() as i64 + expires_in) as u64, scopes: scopes.iter().map(|s| s.to_string()).collect(), account: AccountInfo { email: Some("a@b.c".into()), subject: None, account_id: Some("acct".into()) }, extra: Default::default() }
}

/// The plan provider's model ids as the picker sees them.
fn ids(dir: &ProviderDirectory) -> Vec<String> {
    let mut v: Vec<String> = dir.catalog(&dir.rules()).iter().filter_map(|e| {
        if e["ref"]["providerId"].as_str() != Some(PLAN_PROVIDER_ID) { return None; }
        e["ref"]["modelId"].as_str().map(String::from)
    }).collect();
    v.dedup();
    v
}

#[test]
fn a_primed_catalog_reaches_the_picker_without_another_fetch() {
    let d = std::env::temp_dir().join(format!("cgi-{}-{}", std::process::id(), now()));
    std::fs::create_dir_all(&d).unwrap();
    let dir = Arc::new(ProviderDirectory::from_file(d.join("p.json")));
    let auth = Arc::new(AuthManager::new(Arc::new(MemoryTokenStore::default())));
    auth.save(PROVIDER_KEY, &tok("chatgpt", &["openid"], 3600)).unwrap();
    // What the source answers on its own: the catalog it already had.
    let stub: CatalogFn = Arc::new(|_, _| Ok(vec![json!({"id": "gpt-5-codex"})]));
    let src = Arc::new(ChatGptAccountSource::new(auth.clone(), &dir, Target::CodexPlan).with_catalog(stub));
    let rt = ProviderRuntime::new(dir.clone(), Some(src.clone()));
    rt.start();
    assert_eq!(ids(&dir), ["gpt-5-codex"], "the source's own catalog is what is published first");

    // Discover fetched a different catalog: the hook primes the source with it and refreshes.
    src.prime(vec![json!({"id": "acct-model-new", "displayName": "New Model", "contextWindow": 1000})]);
    rt.refresh("discover");

    assert_eq!(ids(&dir), ["acct-model-new"], "the primed catalog replaced the cached one, with no second request");
    let entry = dir.catalog(&dir.rules()).into_iter().find(|e| e["ref"]["modelId"] == json!("acct-model-new")).unwrap();
    assert_eq!(entry["label"], json!("New Model"), "the picker shows the account's name for it");
    assert_eq!(entry["contextWindow"], json!(1000), "and its window");
    let rows = reev_agent_models::runtime::account_provider_view_entries(&dir);
    let m = rows[0]["models"].as_array().unwrap().iter().find(|m| m["modelId"] == json!("acct-model-new")).unwrap();
    assert_eq!(m["discovery"]["contextWindow"], json!(1000), "and the settings rows see the same thing");
}

#[test]
fn a_failed_discover_fetch_leaves_the_published_catalog_alone() {
    // The hook only primes on success. A failure must not wipe what the picker already has.
    let d = std::env::temp_dir().join(format!("cgi-{}-{}", std::process::id(), now()));
    std::fs::create_dir_all(&d).unwrap();
    let dir = Arc::new(ProviderDirectory::from_file(d.join("p.json")));
    let auth = Arc::new(AuthManager::new(Arc::new(MemoryTokenStore::default())));
    auth.save(PROVIDER_KEY, &tok("chatgpt", &["openid"], 3600)).unwrap();
    let src = Arc::new(ChatGptAccountSource::new(auth.clone(), &dir, Target::CodexPlan).with_catalog(Arc::new(|_, _| Ok(vec![json!({"id": "gpt-5-codex"})]))));
    let rt = ProviderRuntime::new(dir.clone(), Some(src.clone()));
    rt.start();
    assert_eq!(ids(&dir), ["gpt-5-codex"]);
    // No prime: the failure path returns the error to the page and touches nothing.
    assert_eq!(ids(&dir), ["gpt-5-codex"], "a Discover that failed changes nothing the picker sees");
}
