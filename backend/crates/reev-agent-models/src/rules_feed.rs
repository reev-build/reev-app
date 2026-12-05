//! Live ruleset feed: the client-configs release (the same endpoint the coding-plan surface already polls)
//! carries `config.modelConfigRules`, which is our ruleset shape (modelRules / modelApiRules /
//! providerSiteRules, validated by `rule_schema::builtin_model_rules`). Feeding it makes model metadata come
//! from the provider server instead of only the bundled snapshot, with the bundled file as the fallback:
//! a fetch that fails, or a payload that does not validate, leaves the rules in force untouched.
use crate::builtin_release::{decode_zcode_builtin_release, fetch_remote_release, ReleaseHttp};
use crate::directory::ProviderDirectory;
use crate::rules::ModelRules;
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;

/// The ruleset inside a release, validated. `Err` carries why it cannot be used; the caller keeps its rules.
pub fn release_ruleset(release: &Value) -> Result<Value, String> {
    let mcr = &release["config"]["modelConfigRules"];
    if !mcr.is_object() {
        return Err("rules-feed: config.modelConfigRules missing (invalid_type)".into());
    }
    crate::rule_schema::builtin_model_rules(mcr, "config.modelConfigRules").map_err(|e| format!("rules-feed: {e}"))?;
    Ok(mcr.clone())
}

/// Install a release as the active ruleset. Returns the revision in force after the call; `Err` leaves the
/// rules untouched. A release whose revision is not newer than the one in force is ignored (stale CDN answer).
pub fn apply_release(dir: &ProviderDirectory, release: &Value) -> Result<i64, String> {
    let ruleset = release_ruleset(release)?;
    let rules = ModelRules::from_json(&ruleset).map_err(|e| format!("rules-feed: {e}"))?;
    let revision = release["revision"].as_i64().unwrap_or(0);
    Ok(dir.install_release_rules(revision, rules))
}

/// One refresh: fetch, validate, install. `Ok(None)` when the client config names no release (nothing to do);
/// `Err` is a failed or rejected fetch and changes nothing.
pub fn refresh_once(dir: &ProviderDirectory, http: &dyn ReleaseHttp, endpoint_origin: &str, app_version: &str, platform: &str) -> Result<Option<i64>, String> {
    match fetch_remote_release(http, endpoint_origin, app_version, platform, None, &decode_zcode_builtin_release)? {
        None => Ok(None),
        Some(release) => apply_release(dir, &release).map(Some),
    }
}

const HOUR: Duration = Duration::from_secs(3600);
const BACKOFF_START: Duration = Duration::from_secs(60);
const BACKOFF_MAX: Duration = Duration::from_secs(3600);

/// Hourly refresh with exponential backoff on failure (60s doubling to 1h). A failure never changes the
/// rules in force; the next attempt just comes later.
pub fn start_hourly(dir: Arc<ProviderDirectory>, http: Arc<dyn ReleaseHttp>, endpoint_origin: String, app_version: String, platform: String) {
    std::thread::spawn(move || {
        let mut backoff = BACKOFF_START;
        loop {
            match refresh_once(&dir, http.as_ref(), &endpoint_origin, &app_version, &platform) {
                Ok(_) => backoff = BACKOFF_START,
                Err(e) => {
                    eprintln!("rules-feed: {e} (keeping the rules in force, next try in {}s)", backoff.as_secs());
                    backoff = (backoff * 2).min(BACKOFF_MAX);
                }
            }
            let wait = if backoff == BACKOFF_START { HOUR } else { backoff };
            std::thread::sleep(wait);
        }
    });
}
