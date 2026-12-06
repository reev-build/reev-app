//! `ProviderRuntime`: in-process assembly of the provider directory and an optional refreshable account source.
//! Account providers (`account:*`, zhipu-account / chatgpt-account) are fail-closed: until a source says an account is
//! connected, their rules carry `config.access.entitled=false` and can be neither listed nor selected.
use crate::directory::ProviderDirectory;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Model-selection view entries for entitled sign-in account providers (`account:chatgpt-plan`, ...):
/// the picker lists them before personal providers, each builtin model selectable. Fail-closed
/// account providers are never listed.
pub fn account_provider_view_entries(dir: &ProviderDirectory) -> Vec<Value> {
    dir.list_all()
        .iter()
        .filter(|p| is_account_rule(p) && p["config"]["access"]["entitled"] != json!(false))
        .map(|p| {
            // What the account's own catalog says about each model, in its `discovery` section (see
            // `set_account_model_rules`). The settings view passes it through so a model the user never edited
            // shows the account's name instead of the id.
            let rules = dir.rules();
            let api = p["config"]["api"]["type"].as_str().and_then(crate::types::ApiType::parse);
            let base = p["config"]["api"]["baseUrl"].as_str().unwrap_or("");
            let models: Vec<Value> = p["config"]["builtinModelIds"]
                .as_array()
                .map(|ms| {
                    ms.iter()
                        .filter_map(|m| m.as_str())
                        .map(|m| {
                            let resolved = api.and_then(|a| rules.resolve(m, a, base).ok());
                            let discovery = resolved.as_ref().and_then(|r| r.config.get("discovery").cloned()).unwrap_or(Value::Null);
                            // Only a rule that names this model may supply its levels. The provider's catch-all answers
                            // for any id, and a level the provider rejects turns a working send into
                            // `reasoning-level-not-supported`, so an id nothing names gets no list rather than that one.
                            let known = api.is_some_and(|a| rules.has_specific_rule(m, a));
                            let rule_levels = match (known, resolved.as_ref()) {
                                (true, Some(r)) => r.info.reasoning_levels.clone(),
                                _ => vec![],
                            };
                            json!({"modelId": m, "enabled": true, "manual": false, "config": discovery_config(&discovery, &rule_levels), "discovery": discovery})
                        })
                        .collect()
                })
                .unwrap_or_default();
            // Provider-level discovery (ok / failed with code and message / signed out) rides the entry, so an
            // entitled account whose catalog is empty keeps its entry and can say why. The picker skips empty
            // entries on its own (model_selection_view).
            // The provider's own api rides the entry: the settings service reads a model's identity
            // (`config.api.type` / `baseUrl`) off the provider row to resolve its baseline, and an account
            // provider has no row in the personal document. Without this the row answers with an empty
            // identity, the baseline resolver is handed "" and returns nothing.
            json!({"providerId": p["providerId"], "providerName": p["providerName"],
                   "config": {"api": p["config"]["api"].clone()},
                   "models": models, "discovery": p["config"].get("discovery").cloned().unwrap_or(Value::Null)})
        })
        .collect()
}

/// The picker row's `config`: the nested shape the rest of the app reads (`properties` / `optionSpecs`), built from
/// what the account's own catalog says about the model and, where it says nothing, from the bundled rule for that id.
/// This row is where the composer gets its reasoning levels: the reference's model catalog port reads
/// `model.config.optionSpecs.reasoningLevel.values` off every model row of the registry view
/// (apps/zcode-cli/packages/bootstrap/src/app/model-catalog-port.ts:44-52), and the composer's reasoning pill is hidden
/// when that list is empty (packages/ui/src/lib/modelThoughtOption.ts). `properties` carries `displayName` and
/// `contextWindow` for the same reason: the port reads the window from there, and the picker labels a model by its id
/// only when no name reaches it.
/// Rules: the catalog's own levels when it has them, else the bundled rule's list, else none - an id nobody knows gets
/// no levels rather than invented ones. `displayName` is published only when the catalog names the model; the UI falls
/// back to the id, which is better than a name made up from it.
/// The catalog's own levels arrive as `config.discovery.reasoningLevels`: `parse_codex_models` keeps the body's
/// `supported_reasoning_levels` array and `discovered_model_rules` publishes it. No captured Codex `/models` body
/// exists in this tree, so the field is read the way `reev-agent-auth`'s own Codex catalog parser reads it; a body
/// without it publishes no list and the bundled rule supplies one.
pub fn discovery_config(discovery: &Value, rule_levels: &[String]) -> Value {
    let d = discovery.as_object().filter(|d| !d.is_empty());
    let mut props = serde_json::Map::new();
    for k in ["displayName", "contextWindow"] {
        if let Some(v) = d.and_then(|d| d.get(k)).filter(|v| !v.is_null()) { props.insert(k.into(), v.clone()); }
    }
    let discovered = d
        .and_then(|d| d.get("reasoningLevels"))
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<String>>())
        .filter(|l| !l.is_empty());
    let levels = discovered.unwrap_or_else(|| rule_levels.to_vec());
    let mut cfg = serde_json::Map::new();
    if !props.is_empty() { cfg.insert("properties".into(), Value::Object(props)); }
    if !levels.is_empty() { cfg.insert("optionSpecs".into(), json!({"reasoningLevel": {"values": levels}})); }
    Value::Object(cfg)
}

/// The builtin recommended config for one provider identity, with no personal layer: what
/// `provider-settings.resolveModelConfig` returns as `inheritedConfig`, and what the settings model
/// editor diffs a draft against. The rules live in this crate, which reev-services depends on, so the
/// settings service reaches them through a device hook rather than a direct call.
pub fn model_inherited_config(dir: &ProviderDirectory, provider_id: &str, model_id: &str, api: &str, base_url: &str, template_id: Option<&str>) -> Option<Value> {
    let api = crate::types::ApiType::parse(api)?;
    dir.rules().resolve_inherited(model_id, api, base_url, Some(provider_id), template_id).ok().map(|r| r.config)
}

pub fn is_account_rule(rule: &Value) -> bool {
    rule["providerId"].as_str().is_some_and(|i| i.starts_with("account:"))
        || matches!(rule["config"]["access"]["type"].as_str(), Some("zhipu-account") | Some("chatgpt-account"))
}

/// The same rules with every account provider marked not entitled. Idempotent; other providers are untouched.
pub fn fail_closed_account_rules(rules: &[Value]) -> Vec<Value> {
    rules.iter().filter(|r| is_account_rule(r)).map(|r| { let mut r = r.clone(); r["config"]["access"]["entitled"] = json!(false); r }).collect()
}

/// Publishes account provider rules (with `entitled=true` for connected accounts).
pub trait AccountSource: Send + Sync {
    fn snapshot(&self) -> Result<Vec<Value>, String>;
    fn refresh(&self, _reason: &str) -> Result<Vec<Value>, String> { self.snapshot() }
    /// Per-model rules the source's own catalog describes (display name, context window, level default), in each
    /// model rule's `discovery` section so a refresh never writes over a field the user edited. `None` = nothing.
    fn model_rules(&self) -> Option<crate::rules::ModelRules> { None }
}

/// No account sign-in: the built-in account providers, all fail-closed.
pub struct EmptyAccountSource { builtin: Vec<Value> }
impl EmptyAccountSource {
    pub fn new(dir: &ProviderDirectory) -> Self { Self { builtin: dir.builtin_account_rules() } }
}
impl AccountSource for EmptyAccountSource {
    fn snapshot(&self) -> Result<Vec<Value>, String> { Ok(fail_closed_account_rules(&self.builtin)) }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RefreshInfo { pub reason: String, pub at_ms: u64, pub accounts: usize, pub entitled: usize, pub error: Option<String> }

pub struct ProviderRuntime {
    pub directory: Arc<ProviderDirectory>,
    source: Mutex<Arc<dyn AccountSource>>,
    started: AtomicBool,
    last: Mutex<Option<RefreshInfo>>,
}

fn now_ms() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) }

impl ProviderRuntime {
    pub fn new(directory: Arc<ProviderDirectory>, source: Option<Arc<dyn AccountSource>>) -> Self {
        let source = source.unwrap_or_else(|| Arc::new(EmptyAccountSource::new(&directory)));
        Self { directory, source: Mutex::new(source), started: AtomicBool::new(false), last: Mutex::new(None) }
    }
    pub fn set_account_source(&self, s: Arc<dyn AccountSource>) { *self.source.lock().unwrap_or_else(|e| e.into_inner()) = s; }
    pub fn started(&self) -> bool { self.started.load(Ordering::SeqCst) }
    pub fn last_refresh(&self) -> Option<RefreshInfo> { self.last.lock().unwrap_or_else(|e| e.into_inner()).clone() }

    /// Idempotent: the first call publishes the account snapshot.
    pub fn start(&self) -> RefreshInfo {
        if self.started.swap(true, Ordering::SeqCst) { if let Some(l) = self.last_refresh() { return l; } }
        self.refresh("start")
    }
    /// Re-read the account source and mirror it into the directory. A source error never leaves stale entitlements:
    /// the account providers fall back to fail-closed.
    pub fn refresh(&self, reason: &str) -> RefreshInfo {
        self.started.store(true, Ordering::SeqCst);
        let src = self.source.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let (rules, error) = match src.refresh(reason) {
            Ok(r) => (r, None),
            Err(e) => (fail_closed_account_rules(&self.directory.builtin_account_rules()), Some(e)),
        };
        // only account providers may come from the account source
        let rules: Vec<Value> = rules.into_iter().filter(is_account_rule).collect();
        let entitled = rules.iter().filter(|r| r["config"]["access"]["entitled"] != false).count();
        let accounts = rules.len();
        self.directory.set_external_accounts(rules);
        self.directory.set_account_model_rules(src.model_rules());
        let info = RefreshInfo { reason: reason.into(), at_ms: now_ms(), accounts, entitled, error };
        *self.last.lock().unwrap_or_else(|e| e.into_inner()) = Some(info.clone());
        info
    }
    pub fn status(&self) -> Value {
        let l = self.last_refresh();
        json!({"started": self.started(), "generation": self.directory.generation(),
               "lastRefresh": l.map(|l| json!({"reason":l.reason,"atMs":l.at_ms,"accounts":l.accounts,"entitled":l.entitled,"error":l.error}))})
    }
    /// RPC: `provider.runtime.status`, `provider.runtime.refresh {reason?}`.
    pub fn call(&self, method: &str, args: &Value) -> Result<Value, String> {
        match method {
            "provider.runtime.status" => Ok(self.status()),
            "provider.runtime.refresh" => { self.refresh(args["reason"].as_str().filter(|r| !r.is_empty()).unwrap_or("rpc")); Ok(self.status()) }
            _ => Err(format!("unknown method {method}")),
        }
    }
}

#[cfg(test)]
mod row_config_tests {
    use super::*;

    #[test]
    fn discovery_levels_reach_the_row_the_composer_reads() {
        let d = json!({"displayName": "GPT-5.1-Codex-Max", "contextWindow": 400000, "reasoningLevels": ["low", "medium", "high"]});
        let c = discovery_config(&d, &[]);
        assert_eq!(c["optionSpecs"]["reasoningLevel"]["values"], json!(["low", "medium", "high"]), "the composer's list comes from here");
        assert_eq!(c["properties"]["displayName"], json!("GPT-5.1-Codex-Max"));
        assert_eq!(c["properties"]["contextWindow"], json!(400000));
    }

    #[test]
    fn a_known_id_falls_back_to_the_bundled_rule_and_an_unknown_one_stays_empty() {
        let known = discovery_config(&json!({"displayName": "GPT-5"}), &["low".to_string(), "high".to_string()]);
        assert_eq!(known["optionSpecs"]["reasoningLevel"]["values"], json!(["low", "high"]), "a rule we know supplies the list");
        let unknown = discovery_config(&json!({}), &[]);
        assert!(unknown["optionSpecs"]["reasoningLevel"].is_null(), "no invented levels for an id nobody knows");
        assert!(unknown["properties"]["displayName"].is_null(), "no synthesised name: the UI falls back to the id");
    }
}
