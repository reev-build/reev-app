//! Prompt-cache hit-rate harness. Provider caches match an exact prefix of the rendered prompt (tools, then system,
//! then messages), not the JSON key order and not cache markers. `Segments` renders a wire body in that logical order
//! with cache markers and routing keys removed; `CacheSim` plays a conversation against a simulated per-model prefix
//! cache and reports the byte hit rate of every call, so a regression that breaks the byte-stable prefix shows up as a
//! number (and a first divergent segment) without calling a provider.
use crate::types::ApiType;
use serde_json::Value;
use std::collections::HashMap;

/// Strip fields that are not part of a provider's cache key, recursively.
fn clean(v: &Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().filter(|k| !matches!(k.as_str(), "cache_control" | "prompt_cache_key" | "prompt_cache_retention")).collect();
            keys.sort();
            Value::Object(keys.into_iter().map(|k| (k.clone(), clean(&m[k]))).collect())
        }
        Value::Array(a) => Value::Array(a.iter().map(clean).collect()),
        o => o.clone(),
    }
}

/// The prompt as an ordered list of segments: one per tool, the system prompt, then one per message / input item.
pub fn segments(api: ApiType, body: &Value) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let push_all = |v: &Value, out: &mut Vec<String>| if let Some(a) = v.as_array() { for x in a { out.push(clean(x).to_string()); } };
    push_all(&body["tools"], &mut out);
    match api {
        ApiType::AnthropicMessages => { if !body["system"].is_null() { out.push(clean(&body["system"]).to_string()); } push_all(&body["messages"], &mut out); }
        ApiType::OpenAiChat => push_all(&body["messages"], &mut out),
        ApiType::OpenAiResponses => { if !body["instructions"].is_null() { out.push(clean(&body["instructions"]).to_string()); } push_all(&body["input"], &mut out); }
        ApiType::GoogleLive => { if !body["setup"]["systemInstruction"].is_null() { out.push(clean(&body["setup"]["systemInstruction"]).to_string()); } push_all(&body["clientContent"]["turns"], &mut out); }
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    /// Bytes of the longest identical leading run of segments (the part a provider can serve from cache).
    pub cached_bytes: usize,
    pub total_bytes: usize,
    /// cached / total; 0 for the first call of a model or when below the provider's minimum cacheable size.
    pub rate: f64,
    /// Index of the first segment that differs from the previous call of the same model (None when the previous prompt is a prefix).
    pub diverged_at: Option<usize>,
    pub below_minimum: bool,
}

/// Simulated cache: remembers the last prompt per model id (prompt caches are per model) and measures prefix reuse.
pub struct CacheSim {
    /// Smallest prompt (in bytes) a provider will cache at all (about 1024 tokens is typical: 4 KB of text).
    pub min_bytes: usize,
    last: HashMap<String, Vec<String>>,
}
impl CacheSim {
    pub fn new(min_bytes: usize) -> Self { Self { min_bytes, last: HashMap::new() } }
    pub fn observe(&mut self, model: &str, api: ApiType, body: &Value) -> Hit {
        let segs = segments(api, body);
        let total: usize = segs.iter().map(|s| s.len()).sum();
        let prev = self.last.insert(model.to_string(), segs.clone());
        let Some(prev) = prev else { return Hit { cached_bytes: 0, total_bytes: total, rate: 0.0, diverged_at: None, below_minimum: total < self.min_bytes } };
        let n = prev.iter().zip(&segs).take_while(|(a, b)| a == b).count();
        let cached: usize = segs[..n].iter().map(|s| s.len()).sum();
        let below = cached < self.min_bytes;
        let diverged = (n < prev.len()).then_some(n);
        Hit { cached_bytes: if below { 0 } else { cached }, total_bytes: total, rate: if below || total == 0 { 0.0 } else { cached as f64 / total as f64 }, diverged_at: diverged, below_minimum: below }
    }
}
