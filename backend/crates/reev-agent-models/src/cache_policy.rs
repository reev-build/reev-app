//! Per-provider prompt-cache request shaping (applied to the final wire body).
//! * Anthropic (first party): at most 4 `cache_control` breakpoints; optional 1h TTL on all of them
//!   (use it when sessions pause 5-60 min and are expected to be reused at least twice: 2x write vs 1.25x).
//! * OpenAI (first party, Chat and Responses): `prompt_cache_key` = stable session key, which routes requests of one
//!   conversation to the same cache. Never changes mid-session.
//! * Everything else (DeepSeek, GLM, Gemini, Kimi, gateways): implicit caching, nothing is added: a stable prefix is the
//!   only control, and unknown fields are rejected by some gateways.
use crate::types::ApiType;
use serde_json::{json, Value};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CachePolicy {
    /// Ask Anthropic for the 1 hour TTL instead of 5 minutes.
    pub long_ttl: bool,
    /// Send `prompt_cache_key` to OpenAI.
    pub route_key: bool,
}
impl CachePolicy {
    pub fn standard() -> Self { Self { long_ttl: false, route_key: true } }
    /// Rule of thumb from the caching table: pick the long TTL when the typical pause is longer than the short TTL
    /// and at least two reuses are expected.
    pub fn auto(typical_pause_ms: u64, expected_reuses: u32) -> Self {
        Self { long_ttl: typical_pause_ms > 4 * 60_000 && typical_pause_ms <= 55 * 60_000 && expected_reuses >= 2, route_key: true }
    }
}

fn host_is(base_url: &str, host: &str) -> bool {
    base_url.split("://").nth(1).and_then(|r| r.split(['/', ':']).next()).is_some_and(|h| h == host || h.ends_with(&format!(".{host}")))
}

/// Number of `cache_control` markers in a body (tools, system and messages).
pub fn count_breakpoints(v: &Value) -> usize {
    match v {
        Value::Object(o) => o.iter().map(|(k, x)| if k == "cache_control" { 1 } else { count_breakpoints(x) }).sum(),
        Value::Array(a) => a.iter().map(count_breakpoints).sum(),
        _ => 0,
    }
}
/// Remove surplus breakpoints, keeping the first (prefix side) ones plus the very last: the earliest markers anchor the
/// stable prefix and the last one extends the cache over the newest turn.
fn limit_breakpoints(v: &mut Value, max: usize) {
    let total = count_breakpoints(v);
    if total <= max { return; }
    let drop_n = total - max;
    let mut idx = 0usize;
    fn walk(v: &mut Value, idx: &mut usize, total: usize, drop_from: usize, drop_to: usize) {
        match v {
            Value::Object(o) => {
                if o.contains_key("cache_control") {
                    let i = *idx; *idx += 1;
                    if i >= drop_from && i < drop_to && i + 1 != total { o.remove("cache_control"); }
                }
                for (_, x) in o.iter_mut() { walk(x, idx, total, drop_from, drop_to); }
            }
            Value::Array(a) => a.iter_mut().for_each(|x| walk(x, idx, total, drop_from, drop_to)),
            _ => {}
        }
    }
    // drop the markers just before the last one (middle of the conversation first)
    walk(v, &mut idx, total, total - 1 - drop_n, total - 1);
}
fn set_ttl(v: &mut Value, ttl: &str) {
    match v {
        Value::Object(o) => {
            if let Some(cc) = o.get_mut("cache_control").and_then(|c| c.as_object_mut()) { cc.insert("ttl".into(), json!(ttl)); }
            for (_, x) in o.iter_mut() { set_ttl(x, ttl); }
        }
        Value::Array(a) => a.iter_mut().for_each(|x| set_ttl(x, ttl)),
        _ => {}
    }
}

pub fn apply(api: ApiType, base_url: &str, body: &mut Value, policy: &CachePolicy, session_key: Option<&str>) {
    match api {
        ApiType::AnthropicMessages => {
            limit_breakpoints(body, 4);
            if policy.long_ttl && host_is(base_url, "anthropic.com") { set_ttl(body, "1h"); }
        }
        ApiType::GoogleLive => {}
        ApiType::OpenAiChat | ApiType::OpenAiResponses => {
            if policy.route_key && host_is(base_url, "openai.com") {
                if let (Some(k), Some(o)) = (session_key.filter(|k| !k.is_empty()), body.as_object_mut()) { o.entry("prompt_cache_key").or_insert(json!(k)); }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cc() -> Value { json!({"type":"ephemeral"}) }
    #[test]
    fn caps_breakpoints_keeps_first_and_last_and_sets_ttl_only_on_first_party() {
        let mut b = json!({"tools":[{"name":"a","cache_control":cc()}],"system":[{"type":"text","text":"s","cache_control":cc()}],
            "messages":[{"role":"user","content":[{"type":"text","text":"1","cache_control":cc()}]},{"role":"user","content":[{"type":"text","text":"2","cache_control":cc()}]},
                        {"role":"user","content":[{"type":"text","text":"3","cache_control":cc()}]},{"role":"user","content":[{"type":"text","text":"4","cache_control":cc()}]}]});
        apply(ApiType::AnthropicMessages, "https://api.anthropic.com", &mut b, &CachePolicy { long_ttl: true, route_key: false }, None);
        assert_eq!(count_breakpoints(&b), 4);
        assert!(b["tools"][0].get("cache_control").is_some());
        assert!(b["messages"][3]["content"][0].get("cache_control").is_some());
        assert_eq!(b["messages"][3]["content"][0]["cache_control"]["ttl"], "1h");
        let mut g = json!({"messages":[{"content":[{"cache_control":cc()}]}]});
        apply(ApiType::AnthropicMessages, "https://open.bigmodel.cn/api/anthropic", &mut g, &CachePolicy { long_ttl: true, route_key: true }, Some("k"));
        assert!(g["messages"][0]["content"][0]["cache_control"].get("ttl").is_none());
    }
    #[test]
    fn openai_gets_cache_key_others_do_not() {
        let mut b = json!({"model":"m"});
        apply(ApiType::OpenAiResponses, "https://api.openai.com/v1", &mut b, &CachePolicy::standard(), Some("sess1"));
        assert_eq!(b["prompt_cache_key"], "sess1");
        let mut d = json!({"model":"m"});
        apply(ApiType::OpenAiChat, "https://api.deepseek.com", &mut d, &CachePolicy::standard(), Some("sess1"));
        assert!(d.get("prompt_cache_key").is_none());
    }
    #[test]
    fn auto_ttl_rule() {
        assert!(CachePolicy::auto(10 * 60_000, 2).long_ttl);
        assert!(!CachePolicy::auto(60_000, 5).long_ttl);
        assert!(!CachePolicy::auto(10 * 60_000, 1).long_ttl);
    }
}
