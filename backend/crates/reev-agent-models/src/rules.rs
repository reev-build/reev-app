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
    model_rules: Vec<Value>,
    model_api_rules: Vec<Value>,
    site_rules: Vec<Value>,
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
pub(crate) fn deep_merge(a: &mut Value, b: &Value) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => for (k, v) in y {
            if v.is_null() { x.shift_remove(k); } else if let Some(cur) = x.get_mut(k) { deep_merge(cur, v) } else { x.insert(k.clone(), v.clone()); }
        },
        (a, b) => *a = b.clone(),
    }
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
        Ok(Self { model_rules: arr("modelRules"), model_api_rules: arr("modelApiRules"), site_rules: arr("providerSiteRules") })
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
        let mut cfg = json!({});
        let api_s = api.as_str();
        for r in &self.model_rules {
            if is_match(r["modelMatch"].as_str(), model_id, true) { deep_merge(&mut cfg, &r["config"]); }
        }
        for r in &self.model_api_rules {
            if is_match(r["modelMatch"].as_str(), model_id, true) && is_match(r["apiTypeMatch"].as_str(), api_s, false) { deep_merge(&mut cfg, &r["config"]); }
        }
        // A model nothing specific knows about must not inherit the catch-all's 1M window / 128k output.
        let specific = self.has_specific_rule(model_id, api);
        if specific { cfg["_capabilitySource"] = json!("builtin"); } else {
            deep_merge(&mut cfg, &json!({"_capabilitySource":"default","properties":{"contextWindow":SAFE_CONTEXT_WINDOW},"optionSpecs":{"maxOutputTokens":{"max":SAFE_MAX_OUTPUT}}}));
        }
        for r in &self.site_rules {
            if is_match(r["modelMatch"].as_str(), model_id, true) && is_match(r["apiTypeMatch"].as_str(), api_s, false) && is_match(r["baseUrlMatch"].as_str(), base_url, false) {
                deep_merge(&mut cfg, &r["config"]);
            }
        }
        let _ = &cfg;
        let spec = &cfg["optionSpecs"];
        let rmap = spec["reasoningLevel"]["map"].as_str().unwrap_or("{}");
        let default_max = match api {
            ApiType::AnthropicMessages => "{\"max_tokens\":maxOutputTokens}",
            ApiType::OpenAiChat => "{\"max_completion_tokens\":maxOutputTokens}",
            ApiType::OpenAiResponses => "{\"max_output_tokens\":maxOutputTokens}",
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
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn builtin_resolves_glm_and_lookahead() {
        let r = ModelRules::builtin();
        let a = r.resolve("GLM-5.3", ApiType::AnthropicMessages, "https://api.z.ai/api/anthropic").unwrap();
        assert!(a.info.context_window >= 100_000);
        let body = a.maps.apply(&json!({"model":"GLM-5.3"}), "high", 4096).unwrap();
        assert_eq!(body["max_tokens"], 4096);
        assert!(body["thinking"].is_object(), "{body}");
        let o = r.resolve("GLM-4.7", ApiType::OpenAiChat, "https://api.z.ai/api/paas/v4").unwrap();
        let b = o.maps.apply(&json!({}), "disabled", 100).unwrap();
        assert_eq!(b["max_completion_tokens"].as_u64().or(b["max_tokens"].as_u64()), Some(100));
    }
    #[test]
    fn chat_completions_body_emits_max_completion_tokens() {
        // Revision 34's chat-completions catch-all maps the output budget to max_completion_tokens
        // and derives thinking.type from the level. Emitting max_tokens here is what a provider
        // would reject as an unknown parameter, so this row is asserted directly.
        let r = ModelRules::builtin();
        let m = r.resolve("meta/llama-3.1-70b-instruct", ApiType::OpenAiChat, "https://integrate.api.nvidia.com/v1").unwrap();
        for (lvl, want) in [("enabled", "enabled"), ("high", "enabled"), ("disabled", "disabled")] {
            let b = m.maps.apply(&json!({"model": "x"}), lvl, 100).unwrap();
            assert_eq!(b["max_completion_tokens"], 100, "{lvl}: {b}");
            assert!(b.get("max_tokens").is_none(), "{lvl}: max_tokens must not be emitted: {b}");
            assert_eq!(b["thinking"]["type"], want, "{lvl}: {b}");
        }
        // A model that declares reasoning levels still gets its own provider map.
        let q = r.resolve("qwen3.6-plus", ApiType::OpenAiChat, "https://x.example/v1").unwrap();
        assert_eq!(q.maps.apply(&json!({}), "enabled", 10).unwrap()["enable_thinking"], true);
        // Responses: the catch-all derives reasoning.effort, with disabled -> none and enabled -> high.
        let u = r.resolve("some-model", ApiType::OpenAiResponses, "https://x.example/v1").unwrap();
        assert_eq!(u.maps.apply(&json!({}), "high", 10).unwrap()["reasoning"]["effort"], "high");
        assert_eq!(u.maps.apply(&json!({}), "disabled", 10).unwrap()["reasoning"]["effort"], "none");
        let c = r.resolve("gpt-5-codex", ApiType::OpenAiResponses, "https://chatgpt.com/backend-api/codex").unwrap();
        assert_eq!(c.maps.apply(&json!({}), "high", 10).unwrap()["reasoning"]["effort"], "high");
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
}
