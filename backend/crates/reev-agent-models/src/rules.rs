//! Model capability / option-map rules (`modelRules`, `modelApiRules`, `providerSiteRules` of the built-in provider config).
//! Rules are matched with full-string anchoring (`^(?:pattern)$`, model id case-insensitive) and overlaid in
//! that order, later matches override earlier ones (deep merge of `config`). Pattern syntax needs a lookahead
//! (`(?!v)`), hence `fancy-regex` (pure Rust).
use crate::optmap::CompiledOptionMaps;
use crate::types::*;
use fancy_regex::Regex;
use serde_json::{json, Value};

/// Defaults for a model no non-catch-all rule matches.
pub const SAFE_CONTEXT_WINDOW: u64 = 128_000;
pub const SAFE_MAX_OUTPUT: u64 = 8_192;
pub const BUILTIN: &str = include_str!("builtin_model_rules.json");

#[derive(Debug, Clone)]
pub struct ModelRules {
    pub(crate) model_rules: Vec<Value>,
    model_api_rules: Vec<Value>,
    site_rules: Vec<Value>,
    /// `templateModelRules`: exact rules keyed by (templateId, modelId). In revision 34 these are
    /// mostly disables (170 of 254 rows carry `enabled: false`), so `enabled` is an ordinary overlay
    /// value here and never an enable flag.
    template_rules: Vec<Value>,
    /// `builtinProviderModelRules`: exact rules keyed by (providerId, modelId).
    provider_rules: Vec<Value>,
}

#[derive(Debug, Clone)]
pub struct ResolvedModel {
    pub config: Value,
    pub info: ModelInfo,
    pub maps: CompiledOptionMaps,
}

/// Compiled-pattern cache: `resolve` runs per model and tests every rule, so recompiling each
/// fancy-regex each time made catalog()/context_window() take tens of seconds in debug builds.
/// Patterns come from fixed built-in and cached remote rules, so the map stays small; it is
/// capped anyway and cleared if a hostile rule set ever overflows it.
fn full(pat: &str, ci: bool) -> Option<std::sync::Arc<Regex>> {
    use std::sync::{Arc, Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<std::collections::HashMap<(String, bool), Option<Arc<Regex>>>>> = OnceLock::new();
    let mut g = CACHE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    if g.len() > 4096 { g.clear(); }
    g.entry((pat.to_string(), ci))
        .or_insert_with(|| Regex::new(&format!("{}^(?:{pat})$", if ci { "(?i)" } else { "" })).ok().map(Arc::new))
        .clone()
}
fn is_match(pat: Option<&str>, v: &str, ci: bool) -> bool {
    match pat { None => true, Some(p) => full(p, ci).and_then(|r| r.is_match(v).ok()).unwrap_or(false) }
}
pub(crate) fn matches_model(pat: &str, model_id: &str) -> bool { is_match(Some(pat), model_id, true) }
pub(crate) fn deep_merge(a: &mut Value, b: &Value) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => for (k, v) in y {
            if v.is_null() { x.shift_remove(k); } else if let Some(cur) = x.get_mut(k) { deep_merge(cur, v) } else { x.insert(k.clone(), v.clone()); }
        },
        (a, b) => *a = b.clone(),
    }
}

/// A stored personal model rule keeps the editor's flat keys (`contextWindow`, `supportsImage`,
/// `maxOutputTokens`, `reasoningLevels`, `reasoningMapping`, ...); the resolver and the reference's
/// ModelConfigObject speak the nested shape. Expand flat -> nested before an overlay so a personal
/// rule lands where the resolver reads it. A config that already carries `properties` or
/// `optionSpecs` is returned untouched.
pub fn expand_flat_model_config(cfg: &Value) -> Value {
    let Some(o) = cfg.as_object() else { return cfg.clone() };
    if o.contains_key("properties") || o.contains_key("optionSpecs") {
        return cfg.clone();
    }
    let mut out = serde_json::Map::new();
    let mut props = serde_json::Map::new();
    let mut specs = serde_json::Map::new();
    let mut input = serde_json::Map::new();
    let mut reasoning = serde_json::Map::new();
    for (k, v) in o {
        match k.as_str() {
            "enabled" => { out.insert(k.clone(), v.clone()); }
            "useRecommendedConfig" => {}
            "displayName" | "contextWindow" | "supportsToolCall" | "supportsJsonSchemaOutput"
            | "supportsNativeWebSearch" | "supportsMidConversationSystem" | "requiresMfjsToolSchema" => {
                props.insert(k.clone(), v.clone());
            }
            "supportsText" | "supportsImage" | "supportsVideo" | "supportsAudio" | "supportsPdf" => {
                input.insert(k.clone(), v.clone());
            }
            "maxOutputTokens" => { specs.insert("maxOutputTokens".into(), json!({"max": v})); }
            "reasoningLevels" => { reasoning.insert("values".into(), v.clone()); }
            "reasoningMapping" => { reasoning.insert("map".into(), v.clone()); }
            other => { out.insert(other.to_string(), v.clone()); }
        }
    }
    if !input.is_empty() { props.insert("inputFormat".into(), Value::Object(input)); }
    if !reasoning.is_empty() { specs.insert("reasoningLevel".into(), Value::Object(reasoning)); }
    if !props.is_empty() { out.insert("properties".into(), Value::Object(props)); }
    if !specs.is_empty() { out.insert("optionSpecs".into(), Value::Object(specs)); }
    Value::Object(out)
}

/// `normalizeBaseURLForRuleMatch` (model-config.ts:548-559): a base URL is matched with its host lowercased
/// and a default port and trailing slashes dropped, because those do not change which provider it is. Path and
/// query case are part of the identity and stay as sent, and nothing is percent-decoded: a provider whose path
/// is case-sensitive is real, and "normalising" it would be the same class of bug in the other direction.
fn normalize_base_url(raw: &str) -> String {
    let trimmed = raw.trim();
    let Some((scheme, rest)) = trimmed.split_once("://") else {
        return trimmed.trim_end_matches('/').to_string();
    };
    let scheme_lower = scheme.to_ascii_lowercase();
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    let (userinfo, hostport) = match authority.rsplit_once('@') { Some((u, h)) => (Some(u), h), None => (None, authority) };
    let (host, port) = if hostport.starts_with('[') {
        let close = hostport.find(']').unwrap_or(hostport.len().saturating_sub(1));
        (hostport[..=close].to_string(), hostport.get(close + 1..).and_then(|r| r.strip_prefix(':')).map(String::from))
    } else {
        match hostport.rsplit_once(':') {
            Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => (h.to_string(), Some(p.to_string())),
            _ => (hostport.to_string(), None),
        }
    };
    let port = port.filter(|p| !matches!((scheme_lower.as_str(), p.as_str()), ("http", "80") | ("https", "443")));
    let path_end = tail.find(['?', '#']).unwrap_or(tail.len());
    let (path, suffix) = tail.split_at(path_end);
    let mut out = String::new();
    out.push_str(&scheme_lower);
    out.push_str("://");
    if let Some(u) = userinfo { out.push_str(u); out.push('@'); }
    out.push_str(&host.to_ascii_lowercase());
    if let Some(p) = port { out.push(':'); out.push_str(&p); }
    out.push_str(path.trim_end_matches('/'));
    out.push_str(suffix);
    out
}

impl ModelRules {
    /// Parsed once per process (the JSON is large and `rules()` is called per catalog/model lookup);
    /// callers get a cheap-to-own clone.
    pub fn builtin() -> Self {
        static CACHE: std::sync::OnceLock<ModelRules> = std::sync::OnceLock::new();
        CACHE.get_or_init(Self::build_builtin).clone()
    }
    fn build_builtin() -> Self {
        let mut r = Self::from_json(&serde_json::from_str(BUILTIN).expect("builtin rules are valid JSON")).expect("builtin rules shape");
        // ChatGPT plan (Codex backend): no max_output_tokens parameter, reasoning effort + summary, values low..high.
        r.site_rules.push(json!({"modelMatch":".*","apiTypeMatch":"openai-responses","baseUrlMatch":"https://chatgpt\\.com/backend-api/codex/?",
            "config":{"properties":{"contextWindow":272000,"inputFormat":{"supportsText":true,"supportsImage":true}},
            "optionSpecs":{"reasoningLevel":{"values":["low","medium","high"],"map":"{\"reasoning\":{\"effort\":reasoningLevel,\"summary\":\"auto\"}}"},"maxOutputTokens":{"map":"{}"}}}}));
        r
    }
    /// Accepts the `modelConfigRules` object, or a full `{config:{modelConfigRules}}` provider-config document.
    pub fn from_json(v: &Value) -> Result<Self, ModelError> {
        let r = if v["config"]["modelConfigRules"].is_object() { &v["config"]["modelConfigRules"] } else { v };
        let arr = |k: &str| r[k].as_array().cloned().unwrap_or_default();
        if !r.is_object() { return Err(ModelError::Config("model rules must be an object".into())); }
        Ok(Self {
            model_rules: arr("modelRules"),
            model_api_rules: arr("modelApiRules"),
            site_rules: arr("providerSiteRules"),
            template_rules: arr("templateModelRules"),
            provider_rules: arr("builtinProviderModelRules"),
        })
    }
    /// Append `other`'s rules after ours (later rules win).
    pub fn extend(&mut self, other: &ModelRules) {
        self.model_rules.extend(other.model_rules.iter().cloned());
        self.model_api_rules.extend(other.model_api_rules.iter().cloned());
        self.site_rules.extend(other.site_rules.iter().cloned());
    }
    /// Append personal overrides (same rule shape as `modelApiRules`) that win over built-ins.
    pub fn with_overrides(mut self, extra_model_api_rules: Vec<Value>) -> Self {
        self.site_rules.extend(extra_model_api_rules);
        self
    }

    /// True when a rule that names the model (not a `.*` catch-all) matches it.
    pub fn has_specific_rule(&self, model_id: &str, api: ApiType) -> bool {
        let named = |r: &Value| r["modelMatch"].as_str().is_some_and(|p| !p.replace("(?i)", "").replace(".*?", "").replace(".*", "").trim().is_empty());
        self.model_rules.iter().any(|r| named(r) && is_match(r["modelMatch"].as_str(), model_id, true))
            || self.model_api_rules.iter().any(|r| named(r) && is_match(r["modelMatch"].as_str(), model_id, true) && is_match(r["apiTypeMatch"].as_str(), api.as_str(), false))
    }
    pub fn resolve(&self, model_id: &str, api: ApiType, base_url: &str) -> Result<ResolvedModel, ModelError> {
        let cfg = self.base_config(model_id, api, base_url);
        self.finish(cfg, model_id, api)
    }

    /// The three regex-rule layers (model, model-api, provider-site) plus the capability-source mark.
    fn base_config(&self, model_id: &str, api: ApiType, base_url: &str) -> Value {
        let mut cfg = json!({});
        let base_url = normalize_base_url(base_url);
        let base_url = base_url.as_str();
        let api_s = api.as_str();
        for r in &self.model_rules {
            if is_match(r["modelMatch"].as_str(), model_id, true) { deep_merge(&mut cfg, &r["config"]); }
        }
        for r in &self.model_api_rules {
            if is_match(r["modelMatch"].as_str(), model_id, true) && is_match(r["apiTypeMatch"].as_str(), api_s, false) { deep_merge(&mut cfg, &r["config"]); }
        }
        // A catch-all that actually fired is evidence: if a rule produced a window, that is the model's window
        // and the safe defaults must not overwrite it (the model told us 1M and writing 128k over it is not
        // conservative, it is wrong, and wrong in the direction that truncates context). The defaults are for
        // the case where nothing produced a window at all, so an unknown id still has a bound.
        let defaulted = cfg["properties"]["contextWindow"].is_null();
        if defaulted {
            deep_merge(&mut cfg, &json!({"_capabilitySource":"default","properties":{"contextWindow":SAFE_CONTEXT_WINDOW},"optionSpecs":{"maxOutputTokens":{"max":SAFE_MAX_OUTPUT}}}));
        } else {
            cfg["_capabilitySource"] = json!("builtin");
        }
        for r in &self.site_rules {
            if is_match(r["modelMatch"].as_str(), model_id, true) && is_match(r["apiTypeMatch"].as_str(), api_s, false) && is_match(r["baseUrlMatch"].as_str(), base_url, false) {
                deep_merge(&mut cfg, &r["config"]);
            }
        }
        cfg
    }

    /// Option maps and the capability summary for a merged config.
    fn finish(&self, cfg: Value, model_id: &str, api: ApiType) -> Result<ResolvedModel, ModelError> {
        let spec = &cfg["optionSpecs"];
        let rmap = spec["reasoningLevel"]["map"].as_str().unwrap_or("{}");
        let default_max = match api {
            ApiType::AnthropicMessages => "{\"max_tokens\":maxOutputTokens}",
            ApiType::OpenAiChat => "{\"max_completion_tokens\":maxOutputTokens}",
            ApiType::OpenAiResponses => "{\"max_output_tokens\":maxOutputTokens}",
            // Live setup has no output cap the port relies on (unverified per model): leave the frames untouched.
            ApiType::GoogleLive => "{}",
        };
        let mmap = spec["maxOutputTokens"]["map"].as_str().unwrap_or(default_max);
        let maps = CompiledOptionMaps::compile(rmap, mmap).map_err(|e| ModelError::Config(format!("option map for {model_id}: {e}")))?;
        let p = &cfg["properties"];
        let info = ModelInfo {
            model_id: model_id.into(),
            api_type: api,
            context_window: p["contextWindow"].as_u64().unwrap_or(128_000),
            max_output_tokens: spec["maxOutputTokens"]["max"].as_u64(),
            supports_tool_call: p["supportsToolCall"].as_bool().unwrap_or(true),
            supports_image: p["inputFormat"]["supportsImage"].as_bool().unwrap_or(false),
            supports_pdf: p["inputFormat"]["supportsPdf"].as_bool(),
            supports_video: p["inputFormat"]["supportsVideo"].as_bool(),
            reasoning_levels: spec["reasoningLevel"]["values"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
        };
        Ok(ResolvedModel { config: cfg, info, maps })
    }

    /// Full resolution for a provider identity: the regex layers, then the exact groups in reference
    /// order (builtinProviderModelRules by providerId+modelId, then templateModelRules by
    /// templateId+modelId, then the caller's personal exact rules), each an overlay of `config`.
    /// `enabled` is read straight out of the merged config: in the built-in file it is mostly a
    /// disable list, so a resolver that treats it as an enable flag inverts 170 rows.
    pub fn resolve_identity(
        &self,
        model_id: &str,
        api: ApiType,
        base_url: &str,
        provider_id: Option<&str>,
        template_id: Option<&str>,
        personal: &[Value],
    ) -> Result<ResolvedModel, ModelError> {
        let mut cfg = self.base_config(model_id, api, base_url);
        for r in &self.provider_rules {
            if r["modelId"].as_str() == Some(model_id) && provider_id.is_some_and(|p| r["providerId"].as_str() == Some(p)) {
                deep_merge(&mut cfg, &r["config"]);
            }
        }
        for r in &self.template_rules {
            if r["modelId"].as_str() == Some(model_id) && template_id.is_some_and(|t| r["templateId"].as_str() == Some(t)) {
                deep_merge(&mut cfg, &r["config"]);
            }
        }
        for r in personal {
            if r["modelId"].as_str() == Some(model_id) && provider_id.is_some_and(|p| r["providerId"].as_str() == Some(p)) {
                if let Some(c) = r.get("config").filter(|c| c.is_object()) {
                    // Stored personal rules use the editor's flat keys; expand them to the nested
                    // shape the resolver reads (and the reference stores).
                    deep_merge(&mut cfg, &expand_flat_model_config(c));
                }
            }
        }
        self.finish(cfg, model_id, api)
    }

    /// The same identity resolution with no personal rules applied: what this model inherits
    /// from the built-in file for this provider identity. This is the `inheritedConfig` the
    /// settings page diffs a personal draft against, and it must be computed without the
    /// personal layer or a draft would be diffed against itself.
    pub fn resolve_inherited(
        &self,
        model_id: &str,
        api: ApiType,
        base_url: &str,
        provider_id: Option<&str>,
        template_id: Option<&str>,
    ) -> Result<ResolvedModel, ModelError> {
        self.resolve_identity(model_id, api, base_url, provider_id, template_id, &[])
    }

    /// `enabled` as the merged config states it (absent means enabled, matching the reference).
    pub fn enabled_of(config: &Value) -> bool {
        config.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true)
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn builtin_resolves_glm_and_lookahead() {
        let r = ModelRules::builtin();
        let a = r.resolve("GLM-5.3", ApiType::AnthropicMessages, "https://api.z.ai/api/anthropic").unwrap();
        assert!(a.info.context_window >= 100_000);
        let body = a.maps.apply(&json!({"model":"GLM-5.3"}), Some("high"), 4096).unwrap();
        assert_eq!(body["max_tokens"], 4096);
        assert!(body["thinking"].is_object(), "{body}");
        let o = r.resolve("GLM-4.7", ApiType::OpenAiChat, "https://api.z.ai/api/paas/v4").unwrap();
        let b = o.maps.apply(&json!({}), Some("disabled"), 100).unwrap();
        assert_eq!(b["max_completion_tokens"].as_u64().or(b["max_tokens"].as_u64()), Some(100));
    }
    #[test]
    fn unknown_openai_compatible_model_gets_no_reasoning_params() {
        let r = ModelRules::builtin();
        let m = r.resolve("meta/llama-3.1-70b-instruct", ApiType::OpenAiChat, "https://integrate.api.nvidia.com/v1").unwrap();
        for lvl in ["enabled", "disabled", "high"] {
            let b = m.maps.apply(&json!({"model":"x"}), Some(lvl), 100).unwrap();
            for k in ["thinking", "enable_thinking", "reasoning_effort", "reasoning", "max_completion_tokens"] { assert!(b.get(k).is_none(), "{k} leaked: {b}"); }
            assert_eq!(b["max_tokens"], 100);
        }
        // models that declare reasoning still get it
        let q = r.resolve("qwen3.6-plus", ApiType::OpenAiChat, "https://x.example/v1").unwrap();
        assert_eq!(q.maps.apply(&json!({}), Some("enabled"), 10).unwrap()["enable_thinking"], true);
        let c = r.resolve("gpt-5-codex", ApiType::OpenAiResponses, "https://chatgpt.com/backend-api/codex").unwrap();
        assert_eq!(c.maps.apply(&json!({}), Some("high"), 10).unwrap()["reasoning"]["effort"], "high");
        let u = r.resolve("some-model", ApiType::OpenAiResponses, "https://x.example/v1").unwrap();
        assert!(u.maps.apply(&json!({}), Some("high"), 10).unwrap().get("reasoning").is_none());
    }
    #[test]
    fn full_anchoring_and_overrides() {
        assert!(is_match(Some("glm-4"), "GLM-4", true));
        assert!(!is_match(Some("glm-4"), "glm-4.5", true));
        assert!(!is_match(Some(".*glm-4\\.6(?!v).*"), "glm-4.6v", true));
        assert!(is_match(Some(".*glm-4\\.6(?!v).*"), "glm-4.6", true));
        let r = ModelRules::builtin().with_overrides(vec![json!({"modelMatch":"my-model","config":{"properties":{"contextWindow":4242}}})]);
        assert_eq!(r.resolve("my-model", ApiType::OpenAiChat, "http://x").unwrap().info.context_window, 4242);
    }
}

#[cfg(test)]
mod builtin_cache_tests {
    use super::*;
    #[test]
    fn builtin_is_parsed_once_and_repeat_calls_are_fast() {
        let _ = ModelRules::builtin();
        let t = std::time::Instant::now();
        for _ in 0..20 { let _ = ModelRules::builtin(); }
        assert!(t.elapsed() < std::time::Duration::from_secs(5), "repeat builtin() calls must not re-parse: {:?}", t.elapsed());
    }

    #[test]
    fn resolve_all_builtin_models_repeatedly_is_fast() {
        let r = ModelRules::builtin();
        let t = std::time::Instant::now();
        for _ in 0..50 { let _ = r.resolve("gpt-5", ApiType::OpenAiResponses, "https://api.openai.com/v1"); }
        assert!(t.elapsed() < std::time::Duration::from_secs(10), "{:?}", t.elapsed());
    }
    #[test]
    fn template_rules_disable_and_personal_rules_do_not_resurrect() {
        let r = ModelRules::builtin();
        // Revision 34 disables gpt-5.5 on the opencode-zen-responses template.
        let base = r.resolve_identity("gpt-5.5", ApiType::OpenAiResponses, "https://opencode.ai/zen/v1", None, Some("opencode-zen-responses"), &[]).unwrap();
        assert!(!ModelRules::enabled_of(&base.config), "templateModelRules disables gpt-5.5: {}", base.config);
        // A personal rule that only tunes an unrelated key must not flip `enabled` back on.
        let personal = vec![json!({"providerId": "p1", "modelId": "gpt-5.5", "config": {"contextWindow": 123456}})];
        let with_personal = r.resolve_identity("gpt-5.5", ApiType::OpenAiResponses, "https://opencode.ai/zen/v1", Some("p1"), Some("opencode-zen-responses"), &personal).unwrap();
        assert!(!ModelRules::enabled_of(&with_personal.config), "a personal edit must not resurrect a template-disabled model: {}", with_personal.config);
        assert_eq!(with_personal.info.context_window, 123456, "the personal key still applies");
        // The same model under a template that does not disable it stays enabled.
        let other = r.resolve_identity("gpt-5.5", ApiType::OpenAiResponses, "https://opencode.ai/zen/v1", None, Some("opencode-go-responses"), &[]).unwrap();
        assert!(ModelRules::enabled_of(&other.config));
    }

    #[test]
    fn provider_exact_rules_apply_by_provider_identity() {
        let r = ModelRules::builtin();
        let a = r.resolve_identity("GLM-5.3", ApiType::AnthropicMessages, "https://api.z.ai/api/anthropic", Some("account:zai-individual-coding-plan"), None, &[]).unwrap();
        assert!(ModelRules::enabled_of(&a.config));
        // A model with no exact rule keeps the regex-layer result rather than gaining a spurious flag.
        let b = r.resolve_identity("GLM-5.3", ApiType::AnthropicMessages, "https://api.z.ai/api/anthropic", Some("some-other-provider"), None, &[]).unwrap();
        assert!(ModelRules::enabled_of(&b.config));
        // An explicit personal disable wins over the provider rule.
        let personal = vec![json!({"providerId": "account:zai-individual-coding-plan", "modelId": "GLM-5.3", "config": {"enabled": false}})];
        let c = r.resolve_identity("GLM-5.3", ApiType::AnthropicMessages, "https://api.z.ai/api/anthropic", Some("account:zai-individual-coding-plan"), None, &personal).unwrap();
        assert!(!ModelRules::enabled_of(&c.config));
    }

}
