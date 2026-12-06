//! Personal provider config (`provider_config.json`, schemaVersion 1) + model selection default.
//! Unknown leaf structure inside provider/model `config` objects is preserved verbatim; the rule envelopes
//! (strict keys, unique ids, manual-vs-smart exclusivity, `account:` provider access guard) are validated.
use crate::fsutil::{atomic_write, backup_corrupt, with_file_lock};
use crate::{ServiceError, ServiceResult};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;

const SCHEMA_VERSION: i64 = 1;

/// Endpoint edits must not force re-entering the key: when the saved overlay carries no `access.apiKey` (absent or null),
/// keep the stored one. An explicit value (even an empty string) replaces it. No `access` at all keeps the stored `access`.
fn merge_stored_api_key(next: &mut Value, stored: Option<&Value>) {
    let Some(old_access) = stored.and_then(|c| c.get("access")).filter(|a| a.is_object()) else { return };
    let Some(n) = next.as_object_mut() else { return };
    match n.get_mut("access") {
        None | Some(Value::Null) => {
            n.insert("access".into(), old_access.clone());
        }
        Some(Value::Object(a)) => {
            if a.get("apiKey").map_or(true, Value::is_null) {
                if let Some(k) = old_access.get("apiKey").filter(|k| !k.is_null()) {
                    a.insert("apiKey".into(), k.clone());
                }
            }
        }
        _ => {}
    }
}

fn inv<T>(m: impl Into<String>) -> ServiceResult<T> {
    Err(ServiceError::Invalid(m.into()))
}
fn nonempty(label: &str, s: &str) -> ServiceResult<()> {
    if s.trim().is_empty() { inv(format!("{label} must be non-empty")) } else { Ok(()) }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Doc {
    pub provider_order: Option<Vec<String>>,
    pub providers: Vec<Value>,
    pub provider_model_rules: Vec<Value>,
    pub manual_model_rules: Vec<Value>,
    pub default_model_selection: Option<Value>,
}
impl Doc {
    fn empty() -> Self {
        Self { provider_order: None, providers: vec![], provider_model_rules: vec![], manual_model_rules: vec![], default_model_selection: None }
    }
    pub fn encode(&self) -> Value {
        let mut cfg = Map::new();
        if let Some(o) = &self.provider_order {
            cfg.insert("providerOrder".into(), json!(o));
        }
        cfg.insert("providerConfigRules".into(), json!({"providerRules": self.providers}));
        cfg.insert(
            "modelConfigRules".into(),
            json!({"providerModelRules": self.provider_model_rules, "manualProviderModelRules": self.manual_model_rules}),
        );
        if let Some(d) = &self.default_model_selection {
            cfg.insert("defaultModelSelection".into(), d.clone());
        }
        json!({"schemaVersion": SCHEMA_VERSION, "config": cfg})
    }
    pub fn decode(v: &Value) -> ServiceResult<Self> {
        let ver = v.get("schemaVersion").and_then(|x| x.as_i64());
        match ver {
            None => return inv("Provider Config missing schemaVersion"),
            Some(n) if n > SCHEMA_VERSION => return inv(format!("Provider Config schemaVersion {n} is newer than supported {SCHEMA_VERSION}")),
            Some(n) if n < SCHEMA_VERSION => return inv(format!("missing migration for schemaVersion {n}")),
            _ => {}
        }
        let o = v.as_object().ok_or_else(|| ServiceError::Invalid("not an object".into()))?;
        if o.keys().any(|k| k != "schemaVersion" && k != "config") {
            return inv("unknown top-level key");
        }
        let cfg = o.get("config").and_then(|c| c.as_object()).ok_or_else(|| ServiceError::Invalid("config missing".into()))?;
        for k in cfg.keys() {
            if !["providerOrder", "providerConfigRules", "modelConfigRules", "defaultModelSelection"].contains(&k.as_str()) {
                return inv(format!("unknown config key {k}"));
            }
        }
        let provider_order = match cfg.get("providerOrder") {
            None => None,
            Some(Value::Array(a)) => Some(
                a.iter()
                    .map(|x| x.as_str().filter(|s| !s.is_empty()).map(String::from).ok_or_else(|| ServiceError::Invalid("providerOrder entries".into())))
                    .collect::<ServiceResult<Vec<_>>>()?,
            ),
            _ => return inv("providerOrder must be an array"),
        };
        let providers = cfg
            .get("providerConfigRules")
            .and_then(|r| r.get("providerRules"))
            .and_then(|a| a.as_array())
            .cloned()
            .ok_or_else(|| ServiceError::Invalid("providerConfigRules.providerRules missing".into()))?;
        let mrules = cfg.get("modelConfigRules").and_then(|m| m.as_object()).ok_or_else(|| ServiceError::Invalid("modelConfigRules missing".into()))?;
        let pm = mrules.get("providerModelRules").and_then(|a| a.as_array()).cloned().ok_or_else(|| ServiceError::Invalid("providerModelRules missing".into()))?;
        let mm = mrules.get("manualProviderModelRules").and_then(|a| a.as_array()).cloned().ok_or_else(|| ServiceError::Invalid("manualProviderModelRules missing".into()))?;
        let doc = Self {
            provider_order,
            providers,
            provider_model_rules: pm,
            manual_model_rules: mm,
            default_model_selection: cfg.get("defaultModelSelection").cloned(),
        };
        doc.validate()?;
        Ok(doc)
    }
    fn validate(&self) -> ServiceResult<()> {
        let mut ids = std::collections::HashSet::new();
        for p in &self.providers {
            let o = p.as_object().ok_or_else(|| ServiceError::Invalid("provider rule must be an object".into()))?;
            for k in o.keys() {
                if !["providerId", "templateId", "providerName", "enabled", "config"].contains(&k.as_str()) {
                    return inv(format!("unknown provider rule key {k}"));
                }
            }
            let id = o.get("providerId").and_then(|x| x.as_str()).unwrap_or("");
            nonempty("providerId", id)?;
            if !ids.insert(id.to_string()) {
                return inv(format!("duplicate providerId {id}"));
            }
            let cfg = o.get("config").and_then(|c| c.as_object()).ok_or_else(|| ServiceError::Invalid("provider config must be an object".into()))?;
            if cfg.contains_key("builtinModelIds") {
                return inv("personal provider config must not declare builtinModelIds");
            }
            if id.starts_with("account:") && cfg.contains_key("access") {
                return inv("account provider access can only come from built-in config");
            }
        }
        let mut smart = std::collections::HashSet::new();
        for r in &self.provider_model_rules {
            let (p, m) = rule_ids(r)?;
            if !smart.insert((p, m)) {
                return inv("duplicate provider model rule");
            }
        }
        let mut manual = std::collections::HashSet::new();
        for r in &self.manual_model_rules {
            let (p, m) = rule_ids(r)?;
            if smart.contains(&(p.clone(), m.clone())) {
                return inv("model cannot have both smart and manual rules");
            }
            if !manual.insert((p, m)) {
                return inv("duplicate manual model rule");
            }
        }
        if let Some(d) = &self.default_model_selection {
            validate_selection(d)?;
        }
        Ok(())
    }
}

/// Keys the model editor may write into a model rule's config. Anything else is a client typo and is
/// rejected loudly rather than stored: a key that is silently dropped or silently kept surfaces weeks
/// later as a setting that will not stick. `useRecommendedConfig` is a boolean switch, not a value;
/// with it on, a null key clears the stored override (null deletes a key in the merge below).
pub const MODEL_CONFIG_KEYS: [&str; 17] = [
    "enabled", "displayName", "contextWindow", "maxOutputTokens", "inputModalities", "reasoningLevels",
    "reasoningMapping", "supportsJsonSchemaOutput", "supportsNativeWebSearch",
    "supportsMidConversationSystem", "useRecommendedConfig",
    // Flat capability keys the catalog already reads off a stored rule (directory.rs surfaces them
    // straight to the model picker), so the whitelist must not be narrower than the readers.
    "supportsImage", "supportsVideo", "supportsPdf", "supportsAudio", "supportsText", "supportsToolCall",
];

pub fn validate_model_config_keys(cfg: &Value) -> ServiceResult<()> {
    let Some(o) = cfg.as_object() else {
        return Err(ServiceError::Invalid("model config must be an object".into()));
    };
    for k in o.keys() {
        if !MODEL_CONFIG_KEYS.contains(&k.as_str()) {
            return Err(ServiceError::Invalid(format!("unknown model config key {k:?}")));
        }
    }
    if let Some(v) = o.get("useRecommendedConfig") {
        if !v.is_null() && !v.is_boolean() {
            return Err(ServiceError::Invalid("useRecommendedConfig must be a boolean".into()));
        }
    }
    Ok(())
}

fn rule_ids(r: &Value) -> ServiceResult<(String, String)> {
    let o = r.as_object().ok_or_else(|| ServiceError::Invalid("model rule must be an object".into()))?;
    for k in o.keys() {
        if !["providerId", "modelId", "config"].contains(&k.as_str()) {
            return inv(format!("unknown model rule key {k}"));
        }
    }
    let p = o.get("providerId").and_then(|x| x.as_str()).unwrap_or("");
    let m = o.get("modelId").and_then(|x| x.as_str()).unwrap_or("");
    nonempty("providerId", p)?;
    nonempty("modelId", m)?;
    if !o.get("config").is_some_and(|c| c.is_object()) {
        return inv("model rule config must be an object");
    }
    Ok((p.into(), m.into()))
}

/// `{providerId, modelId, options?: {reasoningLevel?}}`, strict, trimmed non-empty.
pub fn validate_selection(v: &Value) -> ServiceResult<()> {
    let o = v.as_object().ok_or_else(|| ServiceError::Invalid("model selection must be an object".into()))?;
    for k in o.keys() {
        if !["providerId", "modelId", "options"].contains(&k.as_str()) {
            return inv(format!("unknown model selection key {k}"));
        }
    }
    for k in ["providerId", "modelId"] {
        nonempty(k, o.get(k).and_then(|x| x.as_str()).unwrap_or(""))?;
    }
    if let Some(opt) = o.get("options") {
        let oo = opt.as_object().ok_or_else(|| ServiceError::Invalid("options must be an object".into()))?;
        if oo.keys().any(|k| k != "reasoningLevel") {
            return inv("unknown option key");
        }
        if let Some(r) = oo.get("reasoningLevel") {
            nonempty("reasoningLevel", r.as_str().unwrap_or(""))?;
        }
    }
    Ok(())
}

pub struct ProviderConfigService {
    file: PathBuf,
    queue: Mutex<()>,
    /// Entitled sign-in account providers (e.g. `account:chatgpt-plan`) for the model-selection
    /// view; supplied by the device wiring, which owns the provider directory.
    account_models: Mutex<Option<Arc<dyn Fn() -> Vec<Value> + Send + Sync>>>,
    /// Live model discovery for sign-in account providers (`account:*`, no stored key): `Some(result)` when the
    /// hook owns the provider id, in the `discoverModels` result shape.
    account_discover: Mutex<Option<AccountDiscover>>,
    /// State of the sign-in accounts behind those providers (`signedIn`, `email`, `planUsageGranted`, usage),
    /// one entry per providerId. Read by the settings view so an account row can render without an API key.
    account_state: Mutex<Option<AccountState>>,
    /// Connectivity probe for those account providers: they have no personal row and no stored key, so the
    /// device hook (which owns the token) answers, in the `testModelConnectivity` result shape.
    account_test: Mutex<Option<AccountTest>>,
    /// Recommended-config engine for the model editor's smart configuration. None until the device
    /// installs it, and then `inheritedConfig` answers null rather than a guessed value.
    model_inherited: Mutex<Option<ModelInherited>>,
}
pub type AccountDiscover = Arc<dyn Fn(&str) -> Option<Value> + Send + Sync>;
/// Per-account settings state: `[{providerId, access{type,accountType}, account{signedIn,email,planUsageGranted,usage?}}]`.
pub type AccountState = Arc<dyn Fn() -> Vec<Value> + Send + Sync>;
/// `(providerId, modelId) -> Some({success, error?})` when the hook owns the provider id.
pub type AccountTest = Arc<dyn Fn(&str, &str) -> Option<Value> + Send + Sync>;
/// Device wiring: the builtin recommended config for one provider identity, with no personal layer
/// (`(providerId, modelId, apiType, baseUrl, templateId) -> Some(nested config)`). Smart configuration
/// diffs a draft against this, so it must never contain the user's own overrides. The engine lives in
/// reev-agent-models, which depends on this crate, so the answer arrives as a hook, the same shape as
/// `AccountTest` above.
pub type ModelInherited = Arc<dyn Fn(&str, &str, &str, &str, Option<&str>) -> Option<Value> + Send + Sync>;

impl ProviderConfigService {
    pub fn new(file: PathBuf) -> Self {
        Self { file, queue: Mutex::new(()), account_models: Mutex::new(None), account_discover: Mutex::new(None), account_state: Mutex::new(None), account_test: Mutex::new(None), model_inherited: Mutex::new(None) }
    }

    /// Device wiring: entitled account providers to merge into the model-selection view.
    pub fn set_account_models(&self, f: Arc<dyn Fn() -> Vec<Value> + Send + Sync>) {
        *self.account_models.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }
    pub fn set_account_discover(&self, f: AccountDiscover) {
        *self.account_discover.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }
    /// Device wiring: sign-in account state for the settings view (the same providers `set_account_models` lists).
    pub fn set_account_state(&self, f: AccountState) {
        *self.account_state.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }
    /// Device wiring: connectivity probe for sign-in account providers (`account:*`).
    pub fn set_account_test(&self, f: AccountTest) {
        *self.account_test.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }
    /// Device wiring: the recommended-config engine (smart configuration's baseline). Without it
    /// `resolveModelConfig` answers `inheritedConfig: null` instead of inventing values.
    pub fn set_model_inherited(&self, f: ModelInherited) {
        *self.model_inherited.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }
    fn inherited_for(&self, provider_id: &str, model_id: &str, api_type: &str, base_url: &str, template_id: Option<&str>) -> Option<Value> {
        let f = self.model_inherited.lock().unwrap_or_else(|e| e.into_inner()).clone();
        f.and_then(|f| f(provider_id, model_id, api_type, base_url, template_id))
    }
    fn read_doc(&self) -> ServiceResult<Doc> {
        let raw = match std::fs::read_to_string(&self.file) {
            Ok(r) => r,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Doc::empty()),
            Err(e) => return Err(e.into()),
        };
        let parsed = serde_json::from_str::<Value>(&raw).map_err(ServiceError::from).and_then(|v| Doc::decode(&v));
        match parsed {
            Ok(d) => Ok(d),
            Err(_) => {
                // invalid file: keep evidence, start from empty (original recovers the same way)
                backup_corrupt(&self.file);
                Ok(Doc::empty())
            }
        }
    }
    fn write_doc(&self, d: &Doc) -> ServiceResult<()> {
        d.validate()?;
        atomic_write(&self.file, serde_json::to_string_pretty(&d.encode())?.as_bytes(), true)
    }
    /// Providers the device wiring knows outside the personal doc (sign-in account providers,
    /// `account:*`). Read through the same hook the model-selection view uses.
    fn account_provider_ids(&self) -> Vec<String> {
        let f = self.account_models.lock().unwrap_or_else(|e| e.into_inner()).clone();
        f.map(|f| f().iter().filter_map(|p| p["providerId"].as_str().map(String::from)).collect()).unwrap_or_default()
    }
    fn update<T>(&self, f: impl FnOnce(&mut Doc) -> ServiceResult<T>) -> ServiceResult<T> {
        let _g = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        with_file_lock(&self.file, || {
            let mut d = self.read_doc()?;
            let r = f(&mut d)?;
            self.write_doc(&d)?;
            Ok(r)
        })
    }

    /// Settings view: ordered providers, each with its models (personal ids, order, enabled flags).
    pub fn get_view(&self) -> ServiceResult<Value> {
        let _g = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        let d = self.read_doc()?;
        Ok(self.view_with_accounts(&d))
    }

    /// The settings view with the entitled sign-in account providers in front: they have no row in the
    /// personal doc, and their card must show the account (signed in, email, usage) instead of an API key.
    fn view_with_accounts(&self, d: &Doc) -> Value {
        let mut v = view(d);
        let accounts = self.account_view_entries(d);
        if !accounts.is_empty() {
            let mut all = accounts;
            if let Some(list) = v["providers"].as_array() {
                all.extend(list.iter().cloned());
            }
            v["providers"] = Value::Array(all);
        }
        self.decorate_model_rows(&mut v, d);
        v
    }

    /// getView model rows carry the two fields the model editor needs for smart configuration:
    /// `inheritedConfig` (the builtin recommendation for this provider identity, with no personal
    /// layer, so a draft is never diffed against itself) and `useRecommendedConfig` (the switch as
    /// stored; absent means follows, and a hand-added model has no recommendation to follow).
    /// They are filled here rather than in `view()` because the engine that knows the
    /// recommendations lives in reev-agent-models, behind the device hook.
    fn decorate_model_rows(&self, v: &mut Value, d: &Doc) {
        let Some(providers) = v["providers"].as_array_mut() else { return };
        for p in providers.iter_mut() {
            let pid = p["providerId"].as_str().unwrap_or("").to_string();
            let api = p["config"]["api"]["type"].as_str().unwrap_or("").to_string();
            let base = p["config"]["api"]["baseUrl"].as_str().unwrap_or("").to_string();
            let template = p["templateId"].as_str().map(String::from);
            let Some(models) = p["models"].as_array_mut() else { continue };
            for m in models.iter_mut() {
                let mid = m["modelId"].as_str().unwrap_or("").to_string();
                let rule = d
                    .manual_model_rules
                    .iter()
                    .chain(d.provider_model_rules.iter())
                    .find(|r| r["providerId"].as_str() == Some(pid.as_str()) && r["modelId"].as_str() == Some(mid.as_str()));
                let manual = d.manual_model_rules.iter().any(|r| r["providerId"].as_str() == Some(pid.as_str()) && r["modelId"].as_str() == Some(mid.as_str()));
                let use_recommended = !manual && stored_use_recommended(rule).unwrap_or(true);
                m["useRecommendedConfig"] = json!(use_recommended);
                // Always present, object or null: a consumer must be able to tell "this model has no
                // recommendation" from "this host did not answer", and an absent key cannot say which.
                // Whether the model follows the baseline is the flag above, not the presence of this.
                m["inheritedConfig"] = self.inherited_for(&pid, &mid, &api, &base, template.as_deref()).unwrap_or(Value::Null);
            }
        }
    }

    /// `provider-settings.resolveModelConfig(providerId, modelId)`: the model editor's baseline and
    /// the switch. `inheritedConfig` is the builtin recommendation for this provider identity with no
    /// personal layer (the thing a draft is diffed against); `config` is what the model resolves to
    /// once the stored rule is applied; `useRecommendedConfig` says whether that rule follows the
    /// recommendation at all. With the switch off the stored config is the whole answer and the
    /// baseline is still reported, because it is what the editor shows the model is not following.
    /// That merge is the only place the flag has an effect, and the reason it is not decoration:
    /// until now it was accepted, validated, merged into the rule and then read by nothing.
    pub fn resolve_model_config(&self, provider_id: &str, model_id: &str) -> ServiceResult<Value> {
        let _g = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        let d = self.read_doc()?;
        let mut rows = d.providers.clone();
        rows.extend(self.account_view_entries(&d));
        let p = rows
            .iter()
            .find(|p| p["providerId"].as_str() == Some(provider_id))
            .cloned()
            .ok_or_else(|| ServiceError::NotFound(format!("provider {provider_id} not found")))?;
        let api = p["config"]["api"]["type"].as_str().unwrap_or("");
        let base = p["config"]["api"]["baseUrl"].as_str().unwrap_or("");
        let template = p["templateId"].as_str();
        let rule = d
            .manual_model_rules
            .iter()
            .chain(d.provider_model_rules.iter())
            .find(|r| r["providerId"].as_str() == Some(provider_id) && r["modelId"].as_str() == Some(model_id));
        let manual = d.manual_model_rules.iter().any(|r| r["providerId"].as_str() == Some(provider_id) && r["modelId"].as_str() == Some(model_id));
        let use_recommended = !manual && stored_use_recommended(rule).unwrap_or(true);
        // The baseline is a fact about the identity, so it is always resolved.
        // The switch decides only whether it is applied - the same conflation
        // that was removed from the catalog rows: hiding the baseline when the
        // model does not follow it made this reply say null for a model whose
        // recommendation the host had in hand.
        let inherited = self.inherited_for(provider_id, model_id, api, base, template);
        let own = nested_model_config(rule.map(|r| &r["config"]));
        let config = match (&inherited, use_recommended) {
            (Some(inh), true) => merge_model_config(inh, &own),
            _ => own,
        };
        Ok(json!({
            "providerId": provider_id,
            "modelId": model_id,
            "useRecommendedConfig": use_recommended,
            "inheritedConfig": inherited.unwrap_or(Value::Null),
            "config": config,
        }))
    }

    /// One settings row per entitled sign-in account provider. Models come from the account catalog the
    /// model-selection view already lists; a model's config is the personal overlay keyed by
    /// providerId+modelId (`setPersonalModelConfig` accepts account providers, so the model editor's
    /// reasoning levels land here). No row while the account is not entitled: the same fail-closed rule
    /// as the picker. An entitled account whose catalog is empty keeps its row: the provider-level discovery
    /// (state, code, message) sits in `config.discovery`, mirroring the account rule, so the card can say why.
    fn account_view_entries(&self, d: &Doc) -> Vec<Value> {
        let models = self.account_models.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let Some(models) = models else { return vec![] };
        let state = self.account_state.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let states: Vec<Value> = state.map(|f| f()).unwrap_or_default();
        models()
            .into_iter()
            .filter_map(|p| {
                let pid = p["providerId"].as_str()?.to_string();
                let st = states.iter().find(|s| s["providerId"].as_str() == Some(pid.as_str())).cloned().unwrap_or(Value::Null);
                let account = if st.is_null() { Value::Null } else { st["account"].clone() };
                let access = if st["access"].is_object() { st["access"].clone() } else { json!({"type": "account"}) };
                let rows: Vec<Value> = p["models"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .map(|m| {
                        let mid = m["modelId"].as_str().unwrap_or("");
                        let rule = d.manual_model_rules.iter().chain(d.provider_model_rules.iter()).find(|r| r["providerId"] == pid && r["modelId"] == mid);
                        let config = merge_account_discovery(nested_model_config(rule.map(|r| &r["config"])), &m["discovery"]);
                        // The catalog lists a model as offered; his own rule can turn it off, and then the row has to
                        // say so or the toggle snaps back on at the next view.
                        let enabled = m["enabled"] != json!(false) && rule.is_none_or(|r| r["config"]["enabled"] != json!(false));
                        json!({"modelId": mid, "enabled": enabled, "manual": rule.is_some(), "config": config})
                    })
                    .collect();
                Some(json!({
                    "providerId": pid,
                    "templateId": Value::Null,
                    "providerName": p["providerName"],
                    "enabled": true,
                    "account": account,
                    // `api` is the identity the settings view and `resolveModelConfig` read off every row
                    // (see decorate_model_rows / resolve_model_config). An account row that omits it hands
                    // the baseline resolver an empty api type, and the model reports no recommendation.
                    "config": {"access": access, "api": p["config"]["api"].clone(), "discovery": p.get("discovery").cloned().unwrap_or(Value::Null)},
                    "models": rows,
                }))
            })
            .collect()
    }

    pub fn create_personal_provider(&self, input: &Value) -> ServiceResult<Value> {
        let template = input.get("templateId").and_then(|x| x.as_str()).map(String::from);
        // Reference facade (config-service.ts createPersonalProvider): providerName is optional and
        // a blank one is not an error — the label falls back to the template name, else "new-provider".
        // The Rust port has no template table, so the template id stands in for its display name.
        let name = input
            .get("providerName")
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(String::from)
            .or_else(|| Some(template.clone().unwrap_or_else(|| "new-provider".into())));
        let initial = input.get("initialConfig").cloned().unwrap_or_else(|| json!({}));
        if !initial.is_object() {
            return inv("initialConfig must be an object");
        }
        let id = format!(
            "personal-{}-{:08x}",
            template.as_deref().unwrap_or("custom"),
            rand::random::<u32>()
        );
        self.update(|d| {
            let mut rule = Map::new();
            rule.insert("providerId".into(), json!(id));
            if let Some(t) = &template {
                rule.insert("templateId".into(), json!(t));
            }
            if let Some(n) = &name {
                rule.insert("providerName".into(), json!(n));
            }
            rule.insert("config".into(), initial.clone());
            d.providers.push(Value::Object(rule));
            let ord = d.provider_order.get_or_insert_with(Vec::new);
            ord.push(id.clone());
            Ok(())
        })?;
        // Reference facade shape: the creation result carries the full updated view so the
        // settings page and the composer picker refresh from one response.
        let view = self.get_view()?;
        Ok(json!({"providerId": id, "view": view}))
    }

    pub fn save_personal_provider_overlay(&self, provider_id: &str, config: &Value, metadata: Option<&Value>) -> ServiceResult<Value> {
        nonempty("providerId", provider_id)?;
        if !config.is_object() {
            return inv("config must be an object");
        }
        // A blank `api.baseUrl` can never send: the engine resolves it per request (reev-agent-models
        // auth.rs) and fails with "provider has no api.baseUrl" while the settings page keeps showing its
        // own value, so the edit looks saved and every send fails. The reference rejects it when the config
        // is parsed; here the settings save is the boundary. Creating a provider without a URL stays
        // allowed: an incomplete provider is simply not executable.
        if config["api"].get("baseUrl").is_some() && config["api"]["baseUrl"].as_str().map(str::trim).unwrap_or("").is_empty() {
            return inv("api.baseUrl must be an http(s) URL");
        }
        let mut config = config.clone();
        strip_view_markers(&mut config);
        // Reference config-service.ts savePersonalProviderOverlay: personal providers are always the
        // standard-personal group. The settings view round-trips the whole config, so a stray group
        // is stripped rather than rejected (the reference throws); a crafted family group can no
        // longer jump the family block in the directory's provider order.
        if let Some(o) = config.as_object_mut() {
            if o.get("group").and_then(Value::as_str).is_some_and(|g| g != "standard-personal") {
                o.remove("group");
            }
        }
        // Reference: providerName metadata is trimmed, a blank name clears the override (null), and a
        // name change must not collide with another provider (case-insensitive). The port checks the
        // personal providers in this doc; it has no builtin name table (reference checks those too).
        let metadata = metadata.map(|m| {
            let mut m = m.clone();
            if let Some(n) = m.get("providerName").and_then(Value::as_str).map(str::trim) {
                m["providerName"] = if n.is_empty() { Value::Null } else { json!(n) };
            }
            m
        });
        if let Some(n) = metadata.as_ref().and_then(|m| m["providerName"].as_str()) {
            let key = n.to_lowercase();
            let d = self.read_doc()?;
            if d.providers.iter().any(|p| p["providerId"].as_str() != Some(provider_id) && p["providerName"].as_str().map(str::trim).map(str::to_lowercase).as_deref() == Some(key.as_str())) {
                return inv(format!("provider name already exists: {n}"));
            }
        }
        let metadata = metadata.as_ref();
        self.update(|d| {
            let existing = d.providers.iter_mut().find(|p| p["providerId"] == provider_id);
            let meta = metadata.and_then(|m| m.as_object());
            match existing {
                Some(p) => {
                    let o = p.as_object_mut().unwrap();
                    let mut next = config.clone();
                    merge_stored_api_key(&mut next, o.get("config"));
                    o.insert("config".into(), next);
                    apply_meta(o, meta);
                }
                None => {
                    let mut o = Map::new();
                    o.insert("providerId".into(), json!(provider_id));
                    o.insert("config".into(), config.clone());
                    apply_meta(&mut o, meta);
                    d.providers.push(Value::Object(o));
                    d.provider_order.get_or_insert_with(Vec::new).push(provider_id.into());
                }
            }
            Ok(())
        })?;
        self.get_view()
    }

    /// `provider-settings.discoverModels(providerId[, draft])`: GET {baseUrl}/models through the
    /// hub (key never leaves the host). Saved config is the target; the draft overlays unsaved edits.
    pub fn discover_models(&self, provider_id: &str, draft: Option<&Value>) -> ServiceResult<Value> {
        let hook = self.account_discover.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(r) = hook.and_then(|h| h(provider_id)) { return Ok(r); }
        let target = self.probe_target(provider_id, draft)?;
        match target {
            Err(message) => Ok(json!({"success": false, "error": {"message": message}})),
            Ok(t) => {
                Ok(crate::provider_connect::discover_models_with(self.probe_client(), &t))
            }
        }
    }

    /// `provider-settings.testModelConnectivity(providerId, modelId)`: one tiny completion through
    /// the reference facade's result shape (`{success, error?.message}`).
    pub fn test_model_connectivity(&self, provider_id: &str, model_id: &str, draft: Option<&Value>) -> ServiceResult<Value> {
        nonempty("modelId", model_id)?;
        // Sign-in account providers (`account:*`) have no personal row and no stored key: the device hook,
        // which owns the token, answers for them.
        let hook = self.account_test.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(r) = hook.and_then(|h| h(provider_id, model_id)) {
            return Ok(r);
        }
        // The draft is what is on screen: an unsaved provider or a typed key tests as typed, exactly like
        // discoverModels. No draft keeps the saved copy.
        let target = self.probe_target(provider_id, draft)?;
        let client = self.probe_client();
        let pid = provider_id.to_string();
        let mid = model_id.to_string();
        let executor = move |_ws: &str, _id: Option<&str>, _p: &str, _m: &str| -> Result<(), String> {
            match &target {
                Err(e) => Err(e.clone()),
                Ok(t) => crate::provider_connect::test_connectivity_with(client.clone(), t, &mid),
            }
        };
        Ok(crate::model_provider::test_provider_settings_connectivity(&executor, "", None, &pid, model_id))
    }

    /// Resolve the probe target: the saved provider's config, overlaid with the unsaved draft.
    fn probe_target(&self, provider_id: &str, draft: Option<&Value>) -> ServiceResult<Result<crate::provider_connect::Target, String>> {
        let d = self.read_doc()?;
        let p = d.providers.iter().find(|p| p["providerId"].as_str() == Some(provider_id));
        let saved = match (p, draft) {
            (Some(p), _) => p["config"].clone(),
            (None, Some(dr)) if dr.get("baseUrl").and_then(Value::as_str).is_some_and(|b| !b.trim().is_empty()) => json!({}),
            (None, _) => return Ok(Err(format!("provider {provider_id:?} not found and no draft baseUrl given"))),
        };
        let mut t = match crate::provider_connect::Target::from_config(&saved) {
            Ok(t) => t,
            Err(e) => match draft {
                // A draft with a baseUrl can stand alone (provider not saved yet / no baseUrl stored).
                Some(_) => crate::provider_connect::Target { base_url: String::new(), api_type: "openai-chat-completions".into(), api_key: None, headers: vec![] },
                None => return Ok(Err(e)),
            },
        };
        if let Some(dr) = draft {
            if let Err(e) = t.overlay_draft(dr) {
                return Ok(Err(e));
            }
        }
        Ok(Ok(t))
    }

    /// Guarded HTTP for probes: the user's own provider config is the opt-in list for intentional
    /// local providers (same policy as the model stack).
    fn probe_client(&self) -> std::sync::Arc<dyn crate::oauth_providers::HttpClient> {
        let urls: Vec<String> = self
            .read_doc()
            .map(|d| {
                d.providers
                    .iter()
                    .filter_map(|p| p["config"]["api"]["baseUrl"].as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        std::sync::Arc::new(crate::http_ureq::UreqClient::guarded_with(crate::net_guard::NetGuardConfig {
            allow_local: crate::provider_connect::allow_local_hosts(urls),
        }))
    }

    pub fn delete_personal_provider(&self, provider_id: &str) -> ServiceResult<Value> {
        self.update(|d| {
            let before = d.providers.len();
            d.providers.retain(|p| p["providerId"] != provider_id);
            if d.providers.len() == before {
                return Err(ServiceError::NotFound(format!("provider {provider_id} not found")));
            }
            d.provider_model_rules.retain(|r| r["providerId"] != provider_id);
            d.manual_model_rules.retain(|r| r["providerId"] != provider_id);
            if let Some(o) = &mut d.provider_order {
                o.retain(|i| i != provider_id);
            }
            if d.default_model_selection.as_ref().is_some_and(|s| s["providerId"] == provider_id) {
                d.default_model_selection = None;
            }
            Ok(())
        })?;
        self.get_view()
    }

    pub fn reorder_personal_providers(&self, ids: &[String]) -> ServiceResult<Value> {
        self.update(|d| {
            let known: Vec<String> = d.providers.iter().filter_map(|p| p["providerId"].as_str().map(String::from)).collect();
            let mut seen = std::collections::HashSet::new();
            let mut next: Vec<String> = ids.iter().filter(|i| known.contains(i) && seen.insert((*i).clone())).cloned().collect();
            for k in &known {
                if !next.contains(k) {
                    next.push(k.clone());
                }
            }
            d.provider_order = Some(next);
            Ok(())
        })?;
        self.get_view()
    }

    fn provider_mut<'a>(d: &'a mut Doc, id: &str) -> ServiceResult<&'a mut Map<String, Value>> {
        d.providers
            .iter_mut()
            .find(|p| p["providerId"] == id)
            .and_then(|p| p["config"].as_object_mut())
            .ok_or_else(|| ServiceError::NotFound(format!("provider {id} not found")))
    }
    fn id_list(cfg: &Map<String, Value>, key: &str) -> Vec<String> {
        cfg.get(key).and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
    }

    pub fn reorder_personal_models(&self, provider_id: &str, ids: &[String]) -> ServiceResult<Value> {
        self.update(|d| {
            let cfg = Self::provider_mut(d, provider_id)?;
            let members = Self::id_list(cfg, "personalModelIds");
            let mut seen = std::collections::HashSet::new();
            let mut next: Vec<String> = ids.iter().filter(|i| members.contains(i) && seen.insert((*i).clone())).cloned().collect();
            for m in members {
                if !next.contains(&m) {
                    next.push(m);
                }
            }
            cfg.insert("modelOrder".into(), json!(next));
            Ok(())
        })?;
        self.get_view()
    }

    pub fn add_personal_model(&self, provider_id: &str, model_id: &str, config: &Value) -> ServiceResult<Value> {
        nonempty("modelId", model_id)?;
        // Same whitelist as the editor's save path: a new model's config goes through the same rule
        // shape, so an unknown key must fail here too instead of landing unvalidated.
        validate_model_config_keys(config)?;
        self.update(|d| {
            let cfg = Self::provider_mut(d, provider_id)?;
            let mut ids = Self::id_list(cfg, "personalModelIds");
            if ids.iter().any(|i| i == model_id) {
                return Err(ServiceError::Conflict(format!("model {model_id} already exists")));
            }
            ids.push(model_id.into());
            cfg.insert("personalModelIds".into(), json!(ids));
            d.manual_model_rules.push(json!({"providerId": provider_id, "modelId": model_id, "config": config}));
            Ok(())
        })?;
        self.get_view()
    }

    pub fn rename_personal_model(&self, provider_id: &str, current: &str, next: &str) -> ServiceResult<Value> {
        nonempty("modelId", next)?;
        self.update(|d| {
            let cfg = Self::provider_mut(d, provider_id)?;
            let mut ids = Self::id_list(cfg, "personalModelIds");
            let pos = ids.iter().position(|i| i == current).ok_or_else(|| ServiceError::NotFound(format!("model {current} not found")))?;
            if current != next && ids.iter().any(|i| i == next) {
                return Err(ServiceError::Conflict(format!("model {next} already exists")));
            }
            ids[pos] = next.into();
            cfg.insert("personalModelIds".into(), json!(ids));
            let order = Self::id_list(cfg, "modelOrder");
            if !order.is_empty() {
                cfg.insert("modelOrder".into(), json!(order.iter().map(|i| if i == current { next.to_string() } else { i.clone() }).collect::<Vec<_>>()));
            }
            for r in d.manual_model_rules.iter_mut().chain(d.provider_model_rules.iter_mut()) {
                if r["providerId"] == provider_id && r["modelId"] == current {
                    r["modelId"] = json!(next);
                }
            }
            if let Some(s) = d.default_model_selection.as_mut() {
                if s["providerId"] == provider_id && s["modelId"] == current {
                    s["modelId"] = json!(next);
                }
            }
            Ok(())
        })?;
        self.get_view()
    }

    pub fn delete_personal_model(&self, provider_id: &str, model_id: &str) -> ServiceResult<Value> {
        self.update(|d| {
            let cfg = Self::provider_mut(d, provider_id)?;
            let mut ids = Self::id_list(cfg, "personalModelIds");
            let n = ids.len();
            ids.retain(|i| i != model_id);
            if ids.len() == n {
                return Err(ServiceError::NotFound(format!("model {model_id} not found")));
            }
            cfg.insert("personalModelIds".into(), json!(ids));
            let order = Self::id_list(cfg, "modelOrder");
            if !order.is_empty() {
                cfg.insert("modelOrder".into(), json!(order.into_iter().filter(|i| i != model_id).collect::<Vec<_>>()));
            }
            let keep = |r: &Value| !(r["providerId"] == provider_id && r["modelId"] == model_id);
            d.manual_model_rules.retain(keep);
            d.provider_model_rules.retain(keep);
            if d.default_model_selection.as_ref().is_some_and(|s| s["providerId"] == provider_id && s["modelId"] == model_id) {
                d.default_model_selection = None;
            }
            Ok(())
        })?;
        self.get_view()
    }

    /// Set only the provider-level `enabled` flag (keeps config, keys and order).
    pub fn save_personal_provider_overlay_meta_enabled(&self, provider_id: &str, enabled: bool) -> ServiceResult<Value> {
        self.update(|d| {
            let p = d.providers.iter_mut().find(|p| p["providerId"] == provider_id).ok_or_else(|| ServiceError::NotFound(format!("provider {provider_id} not found")))?;
            p["enabled"] = json!(enabled);
            Ok(())
        })?;
        self.get_view()
    }

    /// Set only the provider display name.
    pub fn set_personal_provider_name(&self, provider_id: &str, name: &str) -> ServiceResult<Value> {
        let name = name.trim();
        nonempty("providerName", name)?;
        // Same collision rule as save_personal_provider_overlay's providerName metadata.
        {
            let key = name.to_lowercase();
            let d = self.read_doc()?;
            if d.providers.iter().any(|p| p["providerId"].as_str() != Some(provider_id) && p["providerName"].as_str().map(str::trim).map(str::to_lowercase).as_deref() == Some(key.as_str())) {
                return inv(format!("provider name already exists: {name}"));
            }
        }
        self.update(|d| {
            let p = d.providers.iter_mut().find(|p| p["providerId"] == provider_id).ok_or_else(|| ServiceError::NotFound(format!("provider {provider_id} not found")))?;
            p["providerName"] = json!(name);
            Ok(())
        })?;
        self.get_view()
    }

    /// Display name only: the wire modelId is untouched. Empty `label` clears it.
    pub fn set_personal_model_label(&self, provider_id: &str, model_id: &str, label: &str) -> ServiceResult<Value> {
        self.update(|d| {
            // Sign-in account providers have no row in the doc, so the device wiring's hook supplies them -
            // the same set set_personal_model_config accepts.
            let known = d.providers.iter().any(|p| p["providerId"] == provider_id)
                || self.account_provider_ids().iter().any(|id| id == provider_id);
            if !known {
                return Err(ServiceError::NotFound(format!("provider {provider_id} not found")));
            }
            let l = label.trim();
            let rule = d.manual_model_rules.iter_mut().chain(d.provider_model_rules.iter_mut()).find(|r| r["providerId"] == provider_id && r["modelId"] == model_id);
            match rule {
                Some(r) => {
                    if !r["config"].is_object() { r["config"] = json!({}); }
                    if l.is_empty() { r["config"].as_object_mut().unwrap().remove("displayName"); } else { r["config"]["displayName"] = json!(l); }
                }
                None if !l.is_empty() => d.provider_model_rules.push(json!({"providerId": provider_id, "modelId": model_id, "config": {"displayName": l}})),
                None => {}
            }
            Ok(())
        })?;
        self.get_view()
    }

    pub fn set_personal_model_enabled(&self, provider_id: &str, model_id: &str, enabled: bool) -> ServiceResult<Value> {
        self.update(|d| {
            let rule = d.manual_model_rules.iter_mut().chain(d.provider_model_rules.iter_mut()).find(|r| r["providerId"] == provider_id && r["modelId"] == model_id);
            match rule {
                Some(r) => {
                    r["config"]["enabled"] = json!(enabled);
                }
                None => {
                    // Account providers live only in the device wiring, not in the doc (see set_personal_model_label).
                    let known = d.providers.iter().any(|p| p["providerId"] == provider_id)
                        || self.account_provider_ids().iter().any(|id| id == provider_id);
                    if !known {
                        return Err(ServiceError::NotFound(format!("provider {provider_id} not found")));
                    }
                    d.provider_model_rules.push(json!({"providerId": provider_id, "modelId": model_id, "config": {"enabled": enabled}}));
                }
            }
            Ok(())
        })?;
        self.get_view()
    }

    /// `provider-settings.setPersonalModelConfig`: merge the model editor's metadata patch into the
    /// model rule's config (displayName, contextWindow, maxOutputTokens, inputModalities,
    /// reasoningLevels, reasoningMapping, supportsJsonSchemaOutput, supportsNativeWebSearch,
    /// supportsMidConversationSystem, useRecommendedConfig; null deletes a key, which is what
    /// clearing an override means once useRecommendedConfig is on). Unknown keys are rejected so a
    /// client typo never lands silently. Returns the full provider-settings view (reference facade
    /// shape).
    pub fn set_personal_model_config(&self, provider_id: &str, model_id: &str, patch: &Value) -> ServiceResult<Value> {
        let patch = patch.as_object().ok_or_else(|| ServiceError::Invalid("patch must be an object".into()))?;
        validate_model_config_keys(&Value::Object(patch.clone()))?;
        // Reference config-service.ts savePersonalModelDraft: a model rule is a personal overlay keyed by
        // providerId+modelId and is valid for any provider whose model exists — sign-in account providers
        // included, which is where most models' reasoning levels are edited. The doc only knows the
        // personal providers, so the account-provider set comes from the device wiring's hook.
        self.update(|d| {
            let known = d.providers.iter().any(|p| p["providerId"] == provider_id)
                || self.account_provider_ids().iter().any(|id| id == provider_id);
            if !known {
                return Err(ServiceError::NotFound(format!("provider {provider_id} not found")));
            }
            let rule = d.manual_model_rules.iter_mut().chain(d.provider_model_rules.iter_mut()).find(|r| r["providerId"] == provider_id && r["modelId"] == model_id);
            match rule {
                Some(r) => {
                    if !r["config"].is_object() { r["config"] = json!({}); }
                    let c = r["config"].as_object_mut().unwrap();
                    for (k, v) in patch {
                        if v.is_null() { c.remove(k); } else { c.insert(k.clone(), v.clone()); }
                    }
                }
                None => {
                    let cfg: Map<String, Value> = patch.iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.clone(), v.clone())).collect();
                    d.provider_model_rules.push(json!({"providerId": provider_id, "modelId": model_id, "config": Value::Object(cfg)}));
                }
            }
            Ok(())
        })?;
        self.get_view()
    }

    pub fn set_default_model_selection(&self, selection: Option<&Value>) -> ServiceResult<Value> {
        if let Some(s) = selection {
            validate_selection(s)?;
        }
        self.update(|d| {
            d.default_model_selection = selection.cloned();
            Ok(())
        })?;
        self.model_selection_view()
    }

    /// Model-selection channel view: enabled models grouped by provider in display order + default.
    pub fn model_selection_view(&self) -> ServiceResult<Value> {
        let _g = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        let d = self.read_doc()?;
        // Entitled sign-in accounts list first (reference facade ranks them before personal providers).
        let mut providers: Vec<Value> = self
            .account_models
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|f| f())
            .unwrap_or_default()
            .into_iter()
            // An entitled account whose catalog is empty (or failed) keeps its settings row with the reason,
            // but there is nothing to pick: the picker skips it, the same rule personal providers follow below.
            .filter(|p| !p["models"].as_array().is_some_and(|m| m.is_empty()))
            .collect();
        let v = view(&d);
        let doc_providers: Vec<Value> = v["providers"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter(|p| p["enabled"] != json!(false))
                    .map(|p| {
                        let models: Vec<Value> = p["models"].as_array().map(|m| m.iter().filter(|x| x["enabled"] != json!(false)).cloned().collect()).unwrap_or_default();
                        json!({"providerId": p["providerId"], "providerName": p["providerName"], "models": models})
                    })
                    .filter(|p| !p["models"].as_array().unwrap().is_empty())
                    .collect()
            })
            .unwrap_or_default();
        for p in doc_providers {
            if !providers.iter().any(|x| x["providerId"] == p["providerId"]) {
                providers.push(p);
            }
        }
        Ok(json!({"providers": providers, "defaultModelSelection": d.default_model_selection}))
    }
}

fn apply_meta(o: &mut Map<String, Value>, meta: Option<&Map<String, Value>>) {
    if let Some(m) = meta {
        for k in ["templateId", "providerName", "enabled"] {
            if let Some(v) = m.get(k) {
                if v.is_null() { o.remove(k); } else { o.insert(k.into(), v.clone()); }
            }
        }
    }
}

fn view(d: &Doc) -> Value {
    let mut ids: Vec<String> = d.provider_order.clone().unwrap_or_default().into_iter().filter(|i| d.providers.iter().any(|p| p["providerId"] == *i)).collect();
    for p in &d.providers {
        let id = p["providerId"].as_str().unwrap_or("").to_string();
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    let providers: Vec<Value> = ids
        .iter()
        .filter_map(|id| d.providers.iter().find(|p| p["providerId"] == *id))
        .map(|p| {
            let cfg = p["config"].as_object().cloned().unwrap_or_default();
            let members = ProviderConfigService::id_list(&cfg, "personalModelIds");
            let order = ProviderConfigService::id_list(&cfg, "modelOrder");
            let mut mids: Vec<String> = order.into_iter().filter(|i| members.contains(i)).collect();
            for m in &members {
                if !mids.contains(m) {
                    mids.push(m.clone());
                }
            }
            let pid = p["providerId"].as_str().unwrap_or("");
            let models: Vec<Value> = mids
                .iter()
                .map(|m| {
                    let rule = d.manual_model_rules.iter().chain(d.provider_model_rules.iter()).find(|r| r["providerId"] == pid && r["modelId"] == *m);
                    let enabled = rule.and_then(|r| r["config"]["enabled"].as_bool()).unwrap_or(true);
                    json!({"modelId": m, "enabled": enabled, "manual": d.manual_model_rules.iter().any(|r| r["providerId"] == pid && r["modelId"] == *m), "config": nested_model_config(rule.map(|r| &r["config"]))})
                })
                .collect();
            json!({
                "providerId": pid,
                "templateId": p.get("templateId").cloned().unwrap_or(Value::Null),
                "providerName": p.get("providerName").cloned().unwrap_or(Value::Null),
                "enabled": p.get("enabled").and_then(|e| e.as_bool()).unwrap_or(true),
                "config": Value::Object(redact_secrets(cfg)),
                "models": models,
            })
        })
        .collect();
    json!({"providers": providers, "defaultModelSelection": d.default_model_selection})
}

/// Reference ModelConfigObject shape (packages/provider/src/config/manual-model-config.ts): the
/// stored rule config is flat (the engine resolves flat keys), the settings UI reads nested
/// properties/optionSpecs. Map at view time, never at rest. Unknown stored keys pass through at
/// the config root so nothing is hidden.
/// Fold the account's own catalog entry into a model's settings config. Discovery keeps its own section, so a
/// value he typed is never mistaken for one the account reported; his fields win where they exist, and a model he
/// never edited still shows the account's name and window instead of the id and the bundled rule's defaults.
fn merge_account_discovery(mut cfg: Value, discovery: &Value) -> Value {
    let Some(d) = discovery.as_object() else { return cfg };
    if d.is_empty() {
        return cfg;
    }
    let Some(o) = cfg.as_object_mut() else { return cfg };
    {
        let props = o.entry("properties").or_insert_with(|| json!({})).as_object_mut().unwrap();
        for k in ["displayName", "contextWindow"] {
            let missing = props.get(k).is_none_or(Value::is_null);
            if missing {
                if let Some(v) = d.get(k) {
                    props.insert(k.into(), v.clone());
                }
            }
        }
        if let Some(lv) = d.get("reasoningLevels").filter(|v| v.as_array().is_some_and(|a| !a.is_empty())) {
            let specs = o.entry("optionSpecs").or_insert_with(|| json!({})).as_object_mut().unwrap();
            let rl = specs.entry("reasoningLevel").or_insert_with(|| json!({})).as_object_mut().unwrap();
            if rl.get("values").is_none_or(Value::is_null) {
                rl.insert("values".into(), lv.clone());
            }
        }
    }
    o.insert("discovery".into(), Value::Object(d.clone()));
    cfg
}

/// The smart-configuration switch as the user stored it. Absent means "follows the recommendation"
/// (reference: `useRecommendedConfig !== false`), which is also what every config written before the
/// switch existed carries: the key had no writer in the app, so honouring it cannot re-resolve an
/// existing model.
fn stored_use_recommended(rule: Option<&Value>) -> Option<bool> {
    rule.and_then(|r| r["config"]["useRecommendedConfig"].as_bool())
}

/// The recommended config under the user's own: objects merge key by key, anything else is replaced
/// by the personal value. Smart configuration is per field - a field the user set wins, a field he
/// never touched keeps following the recommendation.
fn merge_model_config(base: &Value, over: &Value) -> Value {
    match (base.as_object(), over.as_object()) {
        (Some(b), Some(o)) => {
            let mut out = b.clone();
            for (k, v) in o {
                let merged = match out.get(k) {
                    Some(bv) => merge_model_config(bv, v),
                    None => v.clone(),
                };
                out.insert(k.clone(), merged);
            }
            Value::Object(out)
        }
        _ => over.clone(),
    }
}

fn nested_model_config(cfg: Option<&Value>) -> Value {
    let mut out = Map::new();
    let mut properties = Map::new();
    let mut option_specs = Map::new();
    if let Some(f) = cfg.and_then(|c| c.as_object()) {
        if let Some(b) = f.get("enabled").and_then(|v| v.as_bool()) {
            out.insert("enabled".into(), json!(b));
        }
        for k in ["displayName", "contextWindow", "supportsJsonSchemaOutput", "supportsNativeWebSearch", "supportsMidConversationSystem"] {
            if let Some(v) = f.get(k) {
                properties.insert(k.into(), v.clone());
            }
        }
        if let Some(mods) = f.get("inputModalities").and_then(|v| v.as_array()) {
            let has = |n: &str| mods.iter().any(|m| m.as_str() == Some(n));
            properties.insert(
                "inputFormat".into(),
                json!({"supportsText": has("text"), "supportsImage": has("image"), "supportsVideo": has("video"), "supportsAudio": has("audio"), "supportsPdf": has("pdf")}),
            );
        }
        if let Some(v) = f.get("maxOutputTokens") {
            option_specs.insert("maxOutputTokens".into(), json!({"max": v}));
        }
        let mut rl = Map::new();
        if let Some(v) = f.get("reasoningLevels") {
            rl.insert("values".into(), v.clone());
        }
        if let Some(v) = f.get("reasoningMapping") {
            rl.insert("map".into(), v.clone());
        }
        if !rl.is_empty() {
            option_specs.insert("reasoningLevel".into(), Value::Object(rl));
        }
        for (k, v) in f {
            if !["enabled", "displayName", "contextWindow", "supportsJsonSchemaOutput", "supportsNativeWebSearch", "supportsMidConversationSystem", "inputModalities", "maxOutputTokens", "reasoningLevels", "reasoningMapping", "useRecommendedConfig"].contains(&k.as_str()) {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    if !properties.is_empty() {
        out.insert("properties".into(), Value::Object(properties));
    }
    if !option_specs.is_empty() {
        out.insert("optionSpecs".into(), Value::Object(option_specs));
    }
    Value::Object(out)
}

/// The API key never leaves the host in a view: replaced by `apiKeySet: bool`.
/// getView redacts access.apiKey into the apiKeySet marker. A client that echoes the view config
/// back on save must not persist the marker: the stored shape carries only the key itself.
fn strip_view_markers(cfg: &mut Value) {
    if let Some(Value::Object(a)) = cfg.get_mut("access") {
        a.remove("apiKeySet");
    }
}

fn redact_secrets(mut cfg: Map<String, Value>) -> Map<String, Value> {
    if let Some(Value::Object(a)) = cfg.get_mut("access") {
        let set = a.get("apiKey").and_then(|k| k.as_str()).is_some_and(|s| !s.is_empty());
        a.remove("apiKey");
        a.insert("apiKeySet".into(), json!(set));
    }
    cfg
}
