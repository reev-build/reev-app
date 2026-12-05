#![cfg(feature = "auth")]
//! The model row the picker and the composer read. The reference's model catalog port takes a model's reasoning
//! levels from `model.config.optionSpecs.reasoningLevel.values` on the registry row
//! (apps/zcode-cli/packages/bootstrap/src/app/model-catalog-port.ts:44-52) and its default from the last value;
//! the composer hides the reasoning pill when that list is empty. So the row `account_provider_view_entries`
//! publishes must carry that shape, and `displayName` on `config.properties`, not only in the discovery section.
use reev_agent_auth::chatgpt::PROVIDER_KEY;
use reev_agent_auth::manager::AuthManager;
use reev_agent_auth::token::{AccountInfo, MemoryTokenStore, TokenSet};
use reev_agent_models::chatgpt_signin::*;
use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::runtime::ProviderRuntime;
use serde_json::{json, Value};
use std::sync::Arc;

fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() }
fn tok(key: &str, scopes: &[&str], expires_in: i64) -> TokenSet {
    TokenSet { provider: key.into(), client_id: Some("client-1".into()), access_token: "at-secret".into(), refresh_token: Some("rt-secret".into()), id_token: None,
        expires_at: (now() as i64 + expires_in) as u64, scopes: scopes.iter().map(|s| s.to_string()).collect(), account: AccountInfo { email: Some("a@b.c".into()), subject: None, account_id: Some("acct".into()) }, extra: Default::default() }
}

/// Rows for a Codex plan account whose live catalog answers `catalog`.
fn rows(catalog: CatalogFn) -> Vec<Value> {
    let d = std::env::temp_dir().join(format!("rowcfg-{}-{}", std::process::id(), now()));
    std::fs::create_dir_all(&d).unwrap();
    let dir = Arc::new(ProviderDirectory::from_file(d.join("p.json")));
    let auth = Arc::new(AuthManager::new(Arc::new(MemoryTokenStore::default())));
    let src = Arc::new(ChatGptAccountSource::new(auth.clone(), &dir, Target::CodexPlan).with_catalog(catalog));
    let rt = Arc::new(ProviderRuntime::new(dir.clone(), Some(src)));
    rt.start();
    auth.save(PROVIDER_KEY, &tok("chatgpt", &["openid"], 3600)).unwrap();
    rt.refresh("t");
    reev_agent_models::runtime::account_provider_view_entries(&dir)
        .into_iter()
        .find(|e| e["providerId"] == json!(PLAN_PROVIDER_ID))
        .and_then(|e| e["models"].as_array().cloned())
        .unwrap_or_default()
}

fn row<'a>(models: &'a [Value], id: &str) -> &'a Value {
    models.iter().find(|m| m["modelId"] == json!(id)).unwrap_or_else(|| panic!("no row for {id}: {models:?}"))
}

/// The defect Ahmed reported: a discovered model with levels reached the composer with none, so the reasoning pill
/// never appeared. The levels the catalog reports must be the levels on the row the composer reads.
#[test]
fn a_model_with_levels_ends_up_with_them_on_the_row_the_composer_reads() {
    let cat: CatalogFn = Arc::new(|_, _| Ok(vec![json!({
        "id": "gpt-5-codex", "displayName": "GPT-5-Codex", "contextWindow": 272000,
        "reasoningLevels": ["low", "medium", "high"]
    })]));
    let models = rows(cat);
    let r = row(&models, "gpt-5-codex");
    let values = &r["config"]["optionSpecs"]["reasoningLevel"]["values"];
    assert_eq!(values, &json!(["low", "medium", "high"]), "the composer takes its list from here: {r}");
    assert_eq!(r["config"]["properties"]["contextWindow"], json!(272000), "and the window from here: {r}");
    assert_eq!(r["config"]["properties"]["displayName"], json!("GPT-5-Codex"), "the picker labels the row from here: {r}");
    assert_eq!(r["discovery"]["displayName"], json!("GPT-5-Codex"), "the discovery section is unchanged");
}

/// A catalog that reports no levels for an id the bundled rules know still gets a usable list, so a known model is
/// never offered without its pill. The fallback comes from the rule, never from a guess about the model.
#[test]
fn a_known_id_without_catalog_levels_falls_back_to_the_bundled_rule() {
    let cat: CatalogFn = Arc::new(|_, _| Ok(vec![json!({"id": "gpt-5-codex"})]));
    let models = rows(cat);
    let r = row(&models, "gpt-5-codex");
    let values = r["config"]["optionSpecs"]["reasoningLevel"]["values"].as_array().cloned().unwrap_or_default();
    assert!(!values.is_empty(), "a known id keeps its levels: {r}");
    assert!(values.iter().any(|v| v == &json!("high")), "the bundled Codex levels are low/medium/high: {r}");
    assert!(r["config"]["properties"]["displayName"].is_null(), "no catalog name, so no name: the UI falls back to the id");
}

/// An id nobody knows gets no list and no invented name rather than a made-up one.
#[test]
fn an_unknown_id_gets_no_levels_and_no_invented_name() {
    let cat: CatalogFn = Arc::new(|_, _| Ok(vec![json!({"id": "acct-model-zzz"})]));
    let models = rows(cat);
    let r = row(&models, "acct-model-zzz");
    assert!(r["config"]["optionSpecs"].is_null(), "nothing to invent levels from: {r}");
    assert!(r["config"]["properties"].is_null(), "and nothing to name it with: {r}");
}

/// The row is never null any more: an empty object is still a shape the reader can index.
#[test]
fn a_row_with_no_metadata_publishes_an_empty_config_not_null() {
    let cat: CatalogFn = Arc::new(|_, _| Ok(vec![json!({"id": "acct-model-yyy"})]));
    let models = rows(cat);
    let r = row(&models, "acct-model-yyy");
    assert!(r["config"].is_object(), "an object, so `config.optionSpecs` reads as absent rather than crashing: {r}");
}
