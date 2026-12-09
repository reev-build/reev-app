//! Cost-gated clearing of old tool results and large tool-call inputs (Write/Edit bodies).
//!
//! Clearing rewrites the history prefix, so it costs a cache re-write from the first edited message on.
//! It runs only when (a) the cache is already cold (idle past the TTL, warm pings included), (b) the saving over the
//! expected remaining requests beats the re-write at the model's real prices, or (c) the window is nearly full.
//! Cleared content goes to a [`RecallStore`]; the model gets a deterministic tombstone and can restore it with the
//! `Recall` tool. Prices come from the model (`MicroCfg::cfg_for`); an unpriced model returns `None` and the engine
//! keeps capacity-only compaction. Pure planning lives here; the engine applies the plan and persists it.
use crate::types::{Message, Part, Role};
use reev_context::cscontext::{cost_gate, tombstone, CostAwareCfg};
use reev_context::{canonical, est_tokens};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// Durable home for cleared originals (the host supplies one backed by SQLite). `put` returns false on failure so
/// the in-memory copy is kept as the fallback.
pub trait RecallBackend: Send + Sync {
    fn put(&self, session_id: &str, id: &str, text: &str) -> bool;
    fn get_by_id(&self, id: &str) -> Option<String>;
}

/// Originals of cleared content, by recall id. Memory only by default (lost on restart); with a
/// [`RecallBackend`] they survive restarts and memory holds only what the backend refused.
#[derive(Default)]
pub struct RecallStore {
    m: Mutex<HashMap<String, String>>,
    backend: Option<Arc<dyn RecallBackend>>,
}
impl RecallStore {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }
    pub fn with_backend(b: Arc<dyn RecallBackend>) -> Arc<Self> {
        Arc::new(Self { m: Mutex::default(), backend: Some(b) })
    }
    pub fn put(&self, session_id: &str, id: &str, text: String) {
        if let Some(b) = &self.backend {
            if b.put(session_id, id, &text) {
                return;
            }
        }
        self.m.lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string(), text);
    }
    pub fn get(&self, id: &str) -> Option<String> {
        if let Some(t) = self.m.lock().unwrap_or_else(|e| e.into_inner()).get(id).cloned() {
            return Some(t);
        }
        self.backend.as_ref().and_then(|b| b.get_by_id(id))
    }
    /// Closure for `Recall::new`.
    pub fn lookup(self: &Arc<Self>) -> Arc<dyn Fn(&str) -> Option<String> + Send + Sync> {
        let s = self.clone();
        Arc::new(move |id| s.get(id))
    }
}

/// `(model_selection, model)` -> gate config for that model's real prices; `None` = unpriced (gate off).
pub type CfgFor = Arc<dyn Fn(Option<&Value>, Option<&str>) -> Option<CostAwareCfg> + Send + Sync>;

#[derive(Clone)]
pub struct MicroCfg {
    pub cfg_for: CfgFor,
    pub store: Arc<RecallStore>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClearInfo {
    pub name: String,
    /// Original call input as JSON text (the engine hashes it for the recorder).
    pub input_json: String,
    pub tokens: usize,
    /// Assistant requests after the cleared result.
    pub age_requests: u32,
}

#[derive(Debug)]
pub struct Plan {
    pub messages: Vec<Message>,
    pub cleared: usize,
    pub tokens_removed: usize,
    pub net_value: f64,
    pub forced: bool,
    pub cold: bool,
    pub infos: Vec<ClearInfo>,
}

fn part_tokens(p: &Part) -> usize {
    match p {
        Part::Text { text } | Part::Reasoning { text, .. } => est_tokens(text),
        Part::ToolCall { input, name, .. } => est_tokens(&canonical(input)) + est_tokens(name),
        Part::ToolResult { output, .. } => est_tokens(output),
        Part::ToolMedia { images, .. } => images.len() * crate::media_project::IMAGE_TOKENS,
    }
}
pub fn msg_tok(m: &Message) -> usize {
    m.parts.iter().map(part_tokens).sum::<usize>() + 4
}

/// Raw indices of the messages the model sees, in view order (mirrors `engine::model_view`).
fn view_indices(all: &[Message]) -> Vec<usize> {
    let Some(b) = all.iter().rposition(|m| m.kind.as_deref() == Some("compactSummary")) else { return (0..all.len()).collect() };
    let k = all[b].keep_from.as_ref().and_then(|id| all.iter().position(|m| m.id == *id)).filter(|k| *k < b).unwrap_or(b);
    let mut v = vec![b];
    v.extend(k..b);
    v.extend(b + 1..all.len());
    v
}

const MIN_INPUT_CHARS: usize = 800;

pub(crate) fn is_cleared(s: &str) -> bool {
    s.starts_with("[cleared ")
}

fn big_leaf_tokens(v: &Value, min_tokens: usize) -> usize {
    match v {
        Value::String(s) if s.chars().count() >= MIN_INPUT_CHARS && !is_cleared(s) => {
            let t = est_tokens(s);
            if t >= min_tokens { t } else { 0 }
        }
        Value::Array(a) => a.iter().map(|x| big_leaf_tokens(x, min_tokens)).sum(),
        Value::Object(o) => o.values().map(|x| big_leaf_tokens(x, min_tokens)).sum(),
        _ => 0,
    }
}

/// Replace big string leaves by tombstones, storing each original under `{key}#a{n}`.
fn clear_leaves(v: &Value, sid: &str, key: &str, n: &mut usize, min_tokens: usize, store: &RecallStore) -> Value {
    match v {
        Value::String(s) if s.chars().count() >= MIN_INPUT_CHARS && !is_cleared(s) && est_tokens(s) >= min_tokens => {
            let id = format!("{key}#a{n}");
            *n += 1;
            store.put(sid, &id, s.clone());
            Value::String(format!("[cleared {} tokens of input; recall(\"{id}\") restores it]", est_tokens(s)))
        }
        Value::Array(a) => Value::Array(a.iter().map(|x| clear_leaves(x, sid, key, n, min_tokens, store)).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), clear_leaves(x, sid, key, n, min_tokens, store))).collect()),
        _ => v.clone(),
    }
}

#[derive(Clone)]
struct Cand {
    view_pos: usize,
    msg: usize,
    part: usize,
    removed: usize,
    is_input: bool,
}

/// Decide what to clear. `cache_expired`: the cache is cold (idle past TTL, warm pings counted) so the prefix is
/// re-written anyway. Returns `None` when nothing should be cleared.
pub fn plan(all: &[Message], session_id: &str, cfg: &CostAwareCfg, cache_expired: bool, store: &RecallStore) -> Option<Plan> {
    let vi = view_indices(all);
    let view: Vec<&Message> = vi.iter().map(|&i| &all[i]).collect();
    let toks: Vec<usize> = view.iter().map(|m| msg_tok(m)).collect();
    let total: usize = toks.iter().sum();
    // results in view order, newest `keep_recent` protected
    let mut results: Vec<(usize, usize)> = vec![];
    for (p, m) in view.iter().enumerate() {
        for (j, part) in m.parts.iter().enumerate() {
            if matches!(part, Part::ToolResult { .. }) {
                results.push((p, j));
            }
        }
    }
    if results.len() <= cfg.keep_recent {
        return None;
    }
    let protected: HashSet<(usize, usize)> = results[results.len() - cfg.keep_recent..].iter().copied().collect();
    let protected_ids: HashSet<String> = protected
        .iter()
        .filter_map(|&(p, j)| if let Part::ToolResult { id, .. } = &view[p].parts[j] { Some(id.clone()) } else { None })
        .collect();
    let mut cands: Vec<Cand> = vec![];
    for (p, m) in view.iter().enumerate() {
        for (j, part) in m.parts.iter().enumerate() {
            match part {
                Part::ToolResult { output, .. } if !protected.contains(&(p, j)) && !is_cleared(output) => {
                    let t = est_tokens(output);
                    if t >= cfg.min_tokens {
                        let stub = est_tokens(&tombstone(output, "x/xxxxxxxx"));
                        cands.push(Cand { view_pos: p, msg: vi[p], part: j, removed: t.saturating_sub(stub), is_input: false });
                    }
                }
                Part::ToolCall { id, input, .. } if cfg.clear_inputs && !protected_ids.contains(id) => {
                    let t = big_leaf_tokens(input, cfg.min_tokens);
                    if t > 0 {
                        cands.push(Cand { view_pos: p, msg: vi[p], part: j, removed: t.saturating_sub(30), is_input: true });
                    }
                }
                _ => {}
            }
        }
    }
    if cands.is_empty() {
        return None;
    }
    cands.sort_by_key(|c| (c.view_pos, c.part));
    let assistants = view.iter().filter(|m| m.role == Role::Assistant).count() as f64;
    let horizon = if cfg.adaptive_horizon { cfg.horizon.min(assistants).max(1.0) } else { cfg.horizon };
    let forced = cfg.window > 0 && total as f64 >= cfg.force_at * cfg.window as f64;
    let mut suffix_removed = vec![0usize; cands.len() + 1];
    for i in (0..cands.len()).rev() {
        suffix_removed[i] = suffix_removed[i + 1] + cands[i].removed;
    }
    let tail_from: Vec<usize> = {
        let mut t = vec![0usize; toks.len() + 1];
        for i in (0..toks.len()).rev() {
            t[i] = t[i + 1] + toks[i];
        }
        t
    };
    let (mut best, mut best_net) = (None::<usize>, f64::MIN);
    if cache_expired || forced {
        best = Some(0);
        best_net = suffix_removed[0] as f64 * cfg.pricing.cache_read * horizon;
    } else {
        for i in 0..cands.len() {
            let removed = suffix_removed[i];
            let tail_after = (tail_from[cands[i].view_pos].saturating_sub(removed) as f64 * cfg.margin) as usize;
            let d = cost_gate(removed, tail_after, 0, 1, horizon, cfg.pricing);
            if d.clear && d.net_value > best_net {
                best = Some(i);
                best_net = d.net_value;
            }
        }
    }
    let i0 = best?;
    let chosen = &cands[i0..];
    let mut out: Vec<Message> = all.to_vec();
    // original call inputs by call id, for the recorder
    let inputs: HashMap<String, (String, String)> = all
        .iter()
        .flat_map(|m| m.parts.iter())
        .filter_map(|p| if let Part::ToolCall { id, name, input } = p { Some((id.clone(), (name.clone(), input.to_string()))) } else { None })
        .collect();
    let mut infos = vec![];
    let mut tokens_removed = 0usize;
    let n_assist_after = |p: usize| view[p + 1..].iter().filter(|m| m.role == Role::Assistant).count() as u32;
    for c in chosen {
        let age = n_assist_after(c.view_pos);
        // a cleared result takes its images with it (emptied in place so later part indexes stay valid)
        if let Part::ToolResult { id, .. } = &out[c.msg].parts[c.part] {
            let id = id.clone();
            for p in out[c.msg].parts.iter_mut() {
                if let Part::ToolMedia { id: i, images } = p {
                    if *i == id {
                        images.clear();
                    }
                }
            }
        }
        match &mut out[c.msg].parts[c.part] {
            Part::ToolResult { id, name, output, .. } => {
                let key = format!("{session_id}/{id}");
                let t = est_tokens(output);
                store.put(session_id, &key, output.clone());
                *output = tombstone(output, &key);
                let (nm, inp) = inputs.get(id.as_str()).cloned().unwrap_or((name.clone(), String::new()));
                infos.push(ClearInfo { name: nm, input_json: inp, tokens: t, age_requests: age });
                tokens_removed += c.removed;
            }
            Part::ToolCall { id, name, input } if c.is_input => {
                let key = format!("{session_id}/{id}");
                let before = input.to_string();
                let mut n = 0;
                *input = clear_leaves(input, session_id, &key, &mut n, cfg.min_tokens, store);
                infos.push(ClearInfo { name: name.clone(), input_json: before, tokens: c.removed, age_requests: age });
                tokens_removed += c.removed;
            }
            _ => {}
        }
    }
    Some(Plan { messages: out, cleared: chosen.len(), tokens_removed, net_value: best_net, forced, cold: cache_expired, infos })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn msg(role: Role, parts: Vec<Part>) -> Message {
        Message { id: crate::types::new_id("msg"), role, parts, ts: 0, turn_id: None, kind: None, keep_from: None }
    }
    /// `n` rounds of (assistant call, tool result of `chars` characters); call inputs carry `input_chars` of text.
    fn convo(n: usize, chars: usize, input_chars: usize) -> Vec<Message> {
        let mut v = vec![msg(Role::User, vec![Part::Text { text: "go".into() }])];
        for i in 0..n {
            let id = format!("c{i}");
            v.push(msg(Role::Assistant, vec![Part::ToolCall { id: id.clone(), name: "Write".into(), input: json!({"path": "a.rs", "content": "x".repeat(input_chars)}) }]));
            v.push(msg(Role::Tool, vec![Part::ToolResult { id, name: "Write".into(), output: format!("{i}:{}", "y".repeat(chars)), is_error: false }]));
        }
        v
    }
    fn outputs(m: &[Message]) -> Vec<String> {
        m.iter().flat_map(|m| m.parts.iter()).filter_map(|p| if let Part::ToolResult { output, .. } = p { Some(output.clone()) } else { None }).collect()
    }

    #[test]
    fn cold_cache_clears_old_results_keeps_recent_and_recall_restores() {
        let store = RecallStore::new();
        let all = convo(12, 1500, 0);
        let p = plan(&all, "s1", &CostAwareCfg::default(), true, &store).expect("cold clears");
        let o = outputs(&p.messages);
        assert_eq!(o.iter().filter(|x| x.starts_with("[cleared ")).count(), 6);
        assert!(o[6..].iter().all(|x| !x.starts_with("[cleared ")), "last 6 untouched");
        assert!(p.cold && p.tokens_removed > 1000 && p.infos.len() == 6 && p.infos[0].age_requests > p.infos[5].age_requests);
        assert!(o[0].contains("s1/c0"));
        assert!(store.get("s1/c0").unwrap().starts_with("0:yyy"));
        // clearing again is a no-op: tombstones are skipped
        assert!(plan(&p.messages, "s1", &CostAwareCfg::default(), true, &store).is_none());
    }

    #[test]
    fn warm_cache_and_costly_rewrite_does_not_clear() {
        let store = RecallStore::new();
        let all = convo(8, 1100, 0);
        assert!(plan(&all, "s", &CostAwareCfg::default(), false, &store).is_none());
    }

    #[test]
    fn warm_cache_clears_when_savings_beat_the_rewrite() {
        // a huge old result near the end of the history: tiny tail to re-write, big saving
        let store = RecallStore::new();
        let mut all = convo(7, 100, 0);
        if let Part::ToolResult { output, .. } = &mut all[2].parts[0] {
            *output = "z".repeat(40_000);
        }
        let mut cfg = CostAwareCfg::default();
        cfg.keep_recent = 3;
        let p = plan(&all, "s", &cfg, false, &store).expect("saving beats rewrite");
        assert!(!p.cold && !p.forced && p.net_value > 0.0);
        // only the big result is worth clearing: it starts the cleared suffix and the small ones stay
        assert_eq!(p.cleared, 1);
    }

    #[test]
    fn cheaper_reads_make_the_gate_more_conservative() {
        let store = RecallStore::new();
        let mut all = convo(7, 100, 0);
        if let Part::ToolResult { output, .. } = &mut all[2].parts[0] {
            *output = "z".repeat(6_000);
        }
        let mut cfg = CostAwareCfg::default();
        cfg.keep_recent = 3;
        let dear = plan(&all, "s", &cfg, false, &store).is_some();
        cfg.pricing = reev_context::cscontext::Pricing::from_multipliers(0.01, 1.25);
        let cheap = plan(&all, "s", &cfg, false, &store).is_some();
        assert!(dear && !cheap, "dear={dear} cheap={cheap}");
    }

    #[test]
    fn forced_near_a_full_window_even_when_warm() {
        let store = RecallStore::new();
        let all = convo(8, 1100, 0);
        let cfg = CostAwareCfg { window: 2000, ..Default::default() };
        let p = plan(&all, "s", &cfg, false, &store).expect("forced");
        assert!(p.forced);
    }

    #[test]
    fn write_inputs_are_cleared_and_recallable_but_recent_calls_are_kept() {
        let store = RecallStore::new();
        let all = convo(12, 50, 3000);
        let p = plan(&all, "s", &CostAwareCfg::default(), true, &store).expect("clears inputs");
        let inputs: Vec<String> = p.messages.iter().flat_map(|m| m.parts.iter()).filter_map(|x| if let Part::ToolCall { input, .. } = x { Some(input["content"].as_str().unwrap().to_string()) } else { None }).collect();
        assert!(inputs[0].starts_with("[cleared ") && inputs[0].contains("s/c0#a0"));
        assert_eq!(store.get("s/c0#a0").unwrap().len(), 3000);
        assert!(inputs[11].len() == 3000 && inputs[6].len() == 3000, "newest six calls stay");
        assert_eq!(inputs[5].starts_with("[cleared "), true);
    }

    #[test]
    fn arabic_content_is_counted_with_the_arabic_ratio_and_survives_the_store() {
        let store = RecallStore::new();
        let mut all = convo(10, 10, 0);
        if let Part::ToolResult { output, .. } = &mut all[2].parts[0] {
            *output = "مرحبا بالعالم ".repeat(200);
        }
        let p = plan(&all, "s", &CostAwareCfg::default(), true, &store).expect("clears");
        assert!(outputs(&p.messages)[0].starts_with("[cleared "));
        assert!(store.get("s/c0").unwrap().contains("مرحبا"));
    }

    struct Be(Mutex<HashMap<String, String>>, bool);
    impl RecallBackend for Be {
        fn put(&self, _s: &str, id: &str, t: &str) -> bool {
            if self.1 { self.0.lock().unwrap().insert(id.into(), t.into()); }
            self.1
        }
        fn get_by_id(&self, id: &str) -> Option<String> { self.0.lock().unwrap().get(id).cloned() }
    }

    #[test]
    fn backend_holds_originals_and_memory_is_the_fallback() {
        let be = Arc::new(Be(Mutex::default(), true));
        let st = RecallStore::with_backend(be.clone());
        plan(&convo(12, 1500, 0), "s1", &CostAwareCfg::default(), true, &st).unwrap();
        assert!(be.0.lock().unwrap().contains_key("s1/c0") && st.m.lock().unwrap().is_empty());
        assert!(st.get("s1/c0").is_some());
        let bad = Arc::new(Be(Mutex::default(), false));
        let st = RecallStore::with_backend(bad);
        plan(&convo(12, 1500, 0), "s1", &CostAwareCfg::default(), true, &st).unwrap();
        assert!(st.get("s1/c0").is_some(), "memory fallback");
    }
}
