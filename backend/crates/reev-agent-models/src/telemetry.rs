//! Per-turn accounting (`MeteredClient`): tokens, cache-hit ratio, time to first token, reasoning tokens, and a
//! prefix-stability check that explains cache misses (which message first differed from the previous call).
use crate::core_adapter::to_wire_messages;
use crate::shape::{hash_str, hash_value};
use reev_agent_core::traits::{ModelClient, ModelError, ModelEvent, ModelRequest, StopReason};
use reev_agent_core::types::Cancel;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Debug, Clone, PartialEq)]
pub struct PrefixCheck {
    /// The previous request of this conversation is an exact prefix of this one (cache can hit).
    pub stable: bool,
    /// Number of leading messages shared with the previous request.
    pub shared_messages: usize,
    /// Index of the first message that differs from the previous request (None when stable or the head changed).
    pub first_diff: Option<usize>,
    /// System prompt, tools or model changed: the whole cache is invalid.
    pub head_changed: bool,
    /// First request of the conversation: nothing to compare with.
    pub cold: bool,
}

#[derive(Debug, Clone)]
pub struct TurnStats {
    pub seq: u64,
    pub model: String,
    pub ttft_ms: Option<u64>,
    pub total_ms: u64,
    /// Uncached input tokens (cache creation included).
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub reasoning_tokens: u64,
    pub reasoning_estimated: bool,
    /// cache_read / (input + cache_read)
    pub cache_hit_ratio: f64,
    pub prefix: PrefixCheck,
    pub stop: String,
    pub ok: bool,
}
impl TurnStats {
    pub fn to_json(&self) -> Value {
        json!({"seq":self.seq,"model":self.model,"ttftMs":self.ttft_ms,"totalMs":self.total_ms,"inputTokens":self.input_tokens,
            "outputTokens":self.output_tokens,"cacheReadTokens":self.cache_read_tokens,"reasoningTokens":self.reasoning_tokens,
            "reasoningEstimated":self.reasoning_estimated,"cacheHitRatio":self.cache_hit_ratio,"prefixStable":self.prefix.stable,
            "sharedMessages":self.prefix.shared_messages,"firstDiff":self.prefix.first_diff,"headChanged":self.prefix.head_changed,"stop":self.stop,"ok":self.ok})
    }
}

#[derive(Debug, Clone, Default)]
pub struct Summary {
    pub turns: usize,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub reasoning_tokens: u64,
    /// Hit ratio over warm turns only (a stable prefix existed); the cold first turn of a conversation cannot hit.
    pub warm_turns: usize,
    pub warm_hit_ratio: f64,
    pub avg_ttft_ms: Option<u64>,
    /// Warm turns whose prefix was NOT stable: each one is a cache break caused by request shaping.
    pub prefix_breaks: usize,
    /// Hit ratio of the most recent successful turn (context-meter `latestHitRate`).
    pub latest_hit_rate: Option<f64>,
    /// Token-weighted hit ratio over all successful turns: sum(cache_read) / sum(input + cache_read).
    pub weighted_hit_rate: f64,
}
impl Summary {
    pub fn meets_cache_target(&self, target: f64) -> bool { self.warm_turns == 0 || self.warm_hit_ratio >= target }
}

struct Snapshot { head: u64, msgs: Vec<u64> }
#[derive(Default)]
struct State { stats: Vec<TurnStats>, seq: u64, snaps: HashMap<u64, Snapshot> }
type Listener = Box<dyn Fn(&TurnStats) + Send + Sync>;

pub struct MeteredClient {
    inner: Arc<dyn ModelClient>,
    state: Mutex<State>,
    listeners: Mutex<Vec<Listener>>,
    /// Keep at most this many recent turns.
    pub max_turns: usize,
}

impl MeteredClient {
    pub fn new(inner: Arc<dyn ModelClient>) -> Self { Self { inner, state: Default::default(), listeners: Default::default(), max_turns: 1000 } }
    pub fn on_turn(&self, f: impl Fn(&TurnStats) + Send + Sync + 'static) { self.listeners.lock().unwrap_or_else(|e| e.into_inner()).push(Box::new(f)); }
    pub fn turns(&self) -> Vec<TurnStats> { self.state.lock().unwrap_or_else(|e| e.into_inner()).stats.clone() }
    pub fn summary(&self) -> Summary { summarize(&self.turns()) }

    fn check_prefix(&self, req: &ModelRequest) -> PrefixCheck {
        let wire = to_wire_messages(&req.messages);
        let msgs: Vec<u64> = wire.iter().map(hash_value).collect();
        let head = hash_value(&json!({"s": req.system, "t": req.tools.iter().map(|t| json!({"n":t.name,"d":t.description,"i":t.input_schema})).collect::<Vec<_>>(),
            "m": req.model, "sel": req.model_selection}));
        let key = msgs.first().copied().unwrap_or(hash_str("empty"));
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let res = match st.snaps.get(&key) {
            None => PrefixCheck { stable: false, shared_messages: 0, first_diff: None, head_changed: false, cold: true },
            Some(prev) if prev.head != head => PrefixCheck { stable: false, shared_messages: 0, first_diff: None, head_changed: true, cold: false },
            Some(prev) => {
                let shared = prev.msgs.iter().zip(&msgs).take_while(|(a, b)| a == b).count();
                let stable = shared == prev.msgs.len();
                PrefixCheck { stable, shared_messages: shared, first_diff: (!stable).then_some(shared), head_changed: false, cold: false }
            }
        };
        st.snaps.insert(key, Snapshot { head, msgs });
        if st.snaps.len() > 256 { let k = *st.snaps.keys().next().unwrap(); if k != key { st.snaps.remove(&k); } }
        res
    }
}

pub fn summarize(turns: &[TurnStats]) -> Summary {
    let mut s = Summary::default();
    let (mut wi, mut wc, mut ttft_sum, mut ttft_n) = (0u64, 0u64, 0u64, 0u64);
    for t in turns.iter().filter(|t| t.ok) {
        s.turns += 1;
        s.input_tokens += t.input_tokens;
        s.output_tokens += t.output_tokens;
        s.cache_read_tokens += t.cache_read_tokens;
        s.reasoning_tokens += t.reasoning_tokens;
        if let Some(x) = t.ttft_ms { ttft_sum += x; ttft_n += 1; }
        if t.prefix.stable {
            s.warm_turns += 1;
            wi += t.input_tokens;
            wc += t.cache_read_tokens;
        } else if !t.prefix.cold {
            s.prefix_breaks += 1;
        }
    }
    s.latest_hit_rate = turns.iter().rev().find(|t| t.ok).map(|t| t.cache_hit_ratio);
    let tot = s.input_tokens + s.cache_read_tokens;
    s.weighted_hit_rate = if tot == 0 { 0.0 } else { s.cache_read_tokens as f64 / tot as f64 };
    s.warm_hit_ratio = if wi + wc == 0 { 0.0 } else { wc as f64 / (wi + wc) as f64 };
    s.avg_ttft_ms = (ttft_n > 0).then(|| ttft_sum / ttft_n);
    s
}

impl ModelClient for MeteredClient {
    fn stream_timeout_ms(&self) -> Option<u64> { self.inner.stream_timeout_ms() }
    fn last_call_timings(&self) -> Option<(u64, u64)> { self.inner.last_call_timings() }
    fn context_window(&self, model: Option<&str>, selection: Option<&Value>) -> Option<u64> { self.inner.context_window(model, selection) }
    fn stream(&self, req: &ModelRequest, cancel: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        let prefix = self.check_prefix(req);
        let start = Instant::now();
        let mut ttft: Option<u64> = None;
        let mut reasoning_chars = 0usize;
        let mut usage = None;
        let res = self.inner.stream(req, cancel, &mut |ev| match ev {
            ModelEvent::Usage(mut u) => {
                if u.reasoning_tokens == 0 && reasoning_chars > 0 { u.reasoning_tokens = (reasoning_chars as u64).div_ceil(4); usage = Some((u.clone(), true)); } else { usage = Some((u.clone(), false)); }
                emit(ModelEvent::Usage(u));
            }
            other => {
                if ttft.is_none() { ttft = Some(start.elapsed().as_millis() as u64); }
                if let ModelEvent::Reasoning(r) = &other { reasoning_chars += r.chars().count(); }
                emit(other);
            }
        });
        let (u, est) = usage.unwrap_or_default();
        let denom = u.input_tokens + u.cache_read_tokens;
        let stats = {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            st.seq += 1;
            let s = TurnStats {
                seq: st.seq,
                model: req.model.clone().or_else(|| req.model_selection.as_ref().map(|v| format!("{}/{}", v["providerId"].as_str().unwrap_or(""), v["modelId"].as_str().unwrap_or("")))).unwrap_or_default(),
                ttft_ms: ttft, total_ms: start.elapsed().as_millis() as u64,
                input_tokens: u.input_tokens, output_tokens: u.output_tokens, cache_read_tokens: u.cache_read_tokens,
                reasoning_tokens: u.reasoning_tokens, reasoning_estimated: est,
                cache_hit_ratio: if denom == 0 { 0.0 } else { u.cache_read_tokens as f64 / denom as f64 },
                prefix, stop: match &res { Ok(r) => format!("{r:?}"), Err(e) => e.kind.clone() }, ok: res.is_ok(),
            };
            st.stats.push(s.clone());
            let max = self.max_turns.max(1);
            if st.stats.len() > max { let n = st.stats.len() - max; st.stats.drain(..n); }
            s
        };
        for l in self.listeners.lock().unwrap_or_else(|e| e.into_inner()).iter() { l(&stats); }
        res
    }
}

impl reev_agent_core::traits::ModelMiddleware for MeteredClient {
    fn latest_hit_rate(&self) -> Option<f64> {
        self.summary().latest_hit_rate
    }
}
