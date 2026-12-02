//! Replay REEV session exports (`messages.jsonl` and optional `events.jsonl` from `FileStore`) through the
//! context-editing policies and the stuck router, so measurements use real agent behaviour instead of simulators.
//! Pure serde_json: no dependency on reev-agent-core. Tolerates a torn last line like the store does.
use crate::cscontext::{ContextLog, MockProvider, Policy, Pricing};
use crate::router::{Ev, Outcome, Router, StuckCfg, Tier};
use crate::{canonical, est_tokens, msg_tokens};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct CallRec {
    /// Index in `msgs` of the tool RESULT message.
    pub result_idx: usize,
    pub name: String,
    pub args_hash: u64,
    pub is_error: bool,
    pub err_hash: u64,
}

#[derive(Debug, Clone, Default)]
pub struct UsageRec {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Trace {
    /// Wire-style messages (`role` user|assistant|tool, string `content`).
    pub msgs: Vec<Value>,
    /// Model requests: each entry is how many messages preceded an assistant message (the request prefix).
    pub requests: Vec<usize>,
    pub calls: Vec<CallRec>,
    pub usage: Vec<UsageRec>,
}

fn h64(s: &str) -> u64 {
    u64::from_be_bytes(Sha256::digest(s.as_bytes())[..8].try_into().unwrap())
}

fn lines(text: &str) -> Vec<Value> {
    text.lines().filter(|l| !l.trim().is_empty()).filter_map(|l| serde_json::from_str::<Value>(l).ok()).collect()
}

fn u(v: &Value, a: &str, b: &str) -> u64 {
    v.get(a).or_else(|| v.get(b)).and_then(Value::as_u64).unwrap_or(0)
}

/// First line of an error, digits masked, as a stable error signature.
fn err_sig(out: &str) -> u64 {
    let first: String = out.lines().next().unwrap_or("").chars().map(|c| if c.is_ascii_digit() { '#' } else { c }).take(120).collect();
    h64(&first)
}

pub fn parse(messages_jsonl: &str, events_jsonl: Option<&str>) -> Result<Trace, String> {
    let raw = lines(messages_jsonl);
    if raw.is_empty() {
        return Err("no messages parsed".into());
    }
    let mut t = Trace::default();
    let mut call_args: HashMap<String, (String, u64)> = HashMap::new();
    for m in &raw {
        let role = m.get("role").and_then(Value::as_str).unwrap_or("user");
        let parts = m.get("parts").and_then(Value::as_array).cloned().unwrap_or_default();
        let mut text = String::new();
        let mut tool_calls: Vec<Value> = vec![];
        let mut results: Vec<(String, String, String, bool)> = vec![];
        for p in &parts {
            match p.get("type").and_then(Value::as_str) {
                Some("text") => text.push_str(p.get("text").and_then(Value::as_str).unwrap_or("")),
                Some("toolCall") => {
                    let id = p.get("id").and_then(Value::as_str).unwrap_or("").to_string();
                    let name = p.get("name").and_then(Value::as_str).unwrap_or("").to_string();
                    let input = p.get("input").cloned().unwrap_or(Value::Null);
                    call_args.insert(id.clone(), (name.clone(), h64(&canonical(&input))));
                    tool_calls.push(json!({"id": id, "name": name, "args": input}));
                }
                Some("toolResult") => results.push((
                    p.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
                    p.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                    p.get("output").and_then(Value::as_str).unwrap_or("").to_string(),
                    p.get("isError").or_else(|| p.get("is_error")).and_then(Value::as_bool).unwrap_or(false),
                )),
                _ => {} // reasoning is not re-sent by most providers
            }
        }
        if m.get("kind").and_then(Value::as_str) == Some("compactSummary") {
            t.msgs.push(json!({"role":"user","content":text}));
            continue;
        }
        match role {
            "assistant" => {
                t.requests.push(t.msgs.len());
                let mut w = json!({"role":"assistant","content":text});
                if !tool_calls.is_empty() {
                    w["tool_calls"] = Value::Array(tool_calls);
                }
                t.msgs.push(w);
            }
            "tool" => {
                for (id, name, out, err) in results {
                    let (n, ah) = call_args.get(&id).cloned().unwrap_or((name, 0));
                    t.calls.push(CallRec { result_idx: t.msgs.len(), name: n, args_hash: ah, is_error: err, err_hash: if err { err_sig(&out) } else { 0 } });
                    t.msgs.push(json!({"role":"tool","tool_call_id":id,"content":out}));
                }
            }
            _ => t.msgs.push(json!({"role":"user","content":text})),
        }
    }
    if let Some(ev) = events_jsonl {
        for e in lines(ev) {
            if e.get("type").and_then(Value::as_str) == Some("usage") {
                if let Some(us) = e.pointer("/data/usage") {
                    t.usage.push(UsageRec { input: u(us, "inputTokens", "input_tokens"), output: u(us, "outputTokens", "output_tokens"), cache_read: u(us, "cacheReadTokens", "cache_read_tokens") });
                }
            }
        }
    }
    if t.requests.is_empty() {
        return Err("trace has no assistant messages".into());
    }
    Ok(t)
}

/// Tool-result dedup: a tool result whose text is byte-identical to an earlier result (same session) is replaced
/// by a short stub with the content hash, when it is at least `min_tokens`. Applied when the result is stored, so
/// the cached prefix is never rewritten. The stub points at the earlier result; `recall(hash)` restores it.
/// Returns the number of results replaced and the tokens removed.
pub fn dedup_tool_results(msgs: &mut [Value], min_tokens: usize) -> (usize, usize) {
    let mut seen: HashMap<u64, usize> = HashMap::new();
    let (mut n, mut removed) = (0usize, 0usize);
    for i in 0..msgs.len() {
        if msgs[i].get("role").and_then(Value::as_str) != Some("tool") {
            continue;
        }
        let c = msgs[i].get("content").and_then(Value::as_str).unwrap_or("").to_string();
        let t = est_tokens(&c);
        if t < min_tokens {
            continue;
        }
        let h = h64(&c);
        match seen.get(&h) {
            Some(&j) => {
                let stub = format!("[identical to the result of message {j} ({} tokens); recall(\"{h:016x}\") restores it]", t);
                removed += t.saturating_sub(est_tokens(&stub));
                msgs[i]["content"] = json!(stub);
                n += 1;
            }
            None => {
                seen.insert(h, i);
            }
        }
    }
    (n, removed)
}

#[derive(Debug, Clone, Default)]
pub struct TraceStats {
    pub requests: usize,
    pub cost: f64,
    pub cached_tokens: usize,
    pub uncached_tokens: usize,
    pub peak_ctx: usize,
    pub final_ctx: usize,
    /// Calls whose identical earlier call's result was shown cleared at that moment (clear-then-re-read).
    pub reref_after_clear: usize,
    pub cleared_msgs: usize,
    /// Distinct tool results shown cleared in at least one request view.
    pub cleared_results: usize,
    /// Distinct cleared results the agent later re-fetched (the quality-risk count).
    pub reref_results: usize,
    /// Raw tokens of the cleared content at each re-fetch event (repeats counted).
    pub reref_tokens_after_clear: usize,
}

/// Replay the real conversation: before every assistant message, the policy builds the view and the mock
/// provider bills it. No counterfactual agent behaviour: re-reads that really happened stay in the trace
/// (`reref_after_clear` shows how often a policy removed something the agent then fetched again).
pub fn replay_trace(tr: &Trace, policy: &Policy, pricing: Pricing, prefix_tokens: usize) -> TraceStats {
    replay_trace_ex(tr, policy, pricing, prefix_tokens, None)
}

/// Idle-gap model: seconds between the previous request and each request, the cache TTL in seconds, and whether
/// the cost gate knows about expiry (`ttl_aware`).
pub struct Gaps<'a> {
    pub gap_s: &'a [f64],
    pub ttl_s: f64,
    pub ttl_aware: bool,
    /// Cache warming: ping at `ping_at` x TTL of idleness, at most `max_pings` times. Each ping is a cache read of
    /// the whole prefix and renews the TTL. `max_pings == 0` means no warming.
    pub ping_at: f64,
    pub max_pings: u32,
}
impl<'a> Gaps<'a> {
    pub fn new(gap_s: &'a [f64], ttl_s: f64, ttl_aware: bool) -> Self {
        Gaps { gap_s, ttl_s, ttl_aware, ping_at: 0.9, max_pings: 0 }
    }
    /// Longest idle gap after which the cache is still alive (TTL plus the time pings add).
    pub fn effective_ttl(&self) -> f64 {
        self.ttl_s * (1.0 + self.ping_at * self.max_pings as f64)
    }
    /// Pings fired during an idle gap.
    pub fn pings_in(&self, gap: f64) -> u32 {
        if self.max_pings == 0 || self.ping_at <= 0.0 {
            return 0;
        }
        ((gap / (self.ping_at * self.ttl_s)).floor() as u32).min(self.max_pings)
    }
}

/// Seeded gap generator for phone use: most steps follow within seconds, but with probability `p_idle` the user
/// is away for 6 minutes to 3 hours (log-uniform). ASSUMED, not measured.
pub fn gen_gaps(n: usize, p_idle: f64, seed: u64) -> Vec<f64> {
    gen_gaps_range(n, p_idle, seed, 360.0, 10_800.0)
}

/// Like `gen_gaps` with the idle gap log-uniform in `[lo_s, hi_s]` seconds.
pub fn gen_gaps_range(n: usize, p_idle: f64, seed: u64, lo_s: f64, hi_s: f64) -> Vec<f64> {
    let mut x = seed.wrapping_mul(0x9E3779B97F4A7C15) | 1;
    let mut rnd = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 11) as f64 / (1u64 << 53) as f64
    };
    (0..n).map(|_| if rnd() < p_idle { lo_s * (hi_s / lo_s).powf(rnd()) } else { 5.0 + 55.0 * rnd() }).collect()
}

pub fn replay_trace_ex(tr: &Trace, policy: &Policy, pricing: Pricing, prefix_tokens: usize, gaps: Option<&Gaps>) -> TraceStats {
    let mut log = ContextLog::default();
    let mut prov = MockProvider::new(pricing, prefix_tokens);
    let mut st = TraceStats::default();
    let mut next = 0usize;
    let mut prev_tok = 0usize;
    let mut seen_calls: HashMap<(String, u64), usize> = HashMap::new();
    let mut call_by_idx: HashMap<usize, &CallRec> = HashMap::new();
    // message index -> raw tokens, for every result shown cleared in some request view
    let mut cleared: HashMap<usize, usize> = HashMap::new();
    let mut reref_set: std::collections::HashSet<usize> = Default::default();
    for c in &tr.calls {
        call_by_idx.insert(c.result_idx, c);
    }
    for (i, m) in tr.msgs.iter().enumerate() {
        if next < tr.requests.len() && tr.requests[next] == i {
            let view = match policy {
                Policy::None => log.view(),
                Policy::Eager { keep } => crate::clear_old_tool_results(log.raw(), *keep, 200),
                Policy::Batch { window, trigger, keep } => crate::maybe_clear(log.raw(), *window, *trigger, *keep),
                Policy::CostAware(cfg) => {
                    let expired = gaps.map_or(false, |g| g.ttl_aware && g.gap_s.get(next).map_or(false, |&x| x > g.effective_ttl()));
                    log.compact_cost_aware_ex(cfg, expired);
                    log.view()
                }
                Policy::NaiveCompact { .. } => panic!("NaiveCompact is not supported in trace replay; use cscontext::replay"),
            };
            let tok: usize = view.iter().map(msg_tokens).sum::<usize>() + prefix_tokens;
            st.peak_ctx = st.peak_ctx.max(tok);
            st.final_ctx = tok;
            st.cleared_msgs = 0;
            for (j, vm) in view.iter().enumerate() {
                let c = vm.get("content").and_then(Value::as_str).unwrap_or("");
                if c == crate::CLEARED || c.starts_with("[cleared ") {
                    st.cleared_msgs += 1;
                    // view indices match trace indices (policies only rewrite content), so the raw size is known
                    cleared.insert(j, tr.msgs.get(j).map(msg_tokens).unwrap_or(0));
                }
            }
            let expired_bill = gaps.map_or(false, |g| g.gap_s.get(next).map_or(false, |&x| x > g.effective_ttl()));
            if let Some(g) = gaps {
                // pings fired during the idle gap before this request read the previous prefix from cache
                let n = g.gap_s.get(next).map_or(0, |&x| g.pings_in(x));
                prov.cost += n as f64 * prev_tok as f64 * pricing.cache_read;
            }
            prov.bill_after(&view, expired_bill);
            prev_tok = tok;
            st.requests += 1;
            next += 1;
            // inspect calls made by this assistant message against the view
            if let Some(tcs) = m.get("tool_calls").and_then(Value::as_array) {
                for tc in tcs {
                    let key = (tc["name"].as_str().unwrap_or("").to_string(), h64(&canonical(&tc["args"])));
                    if let Some(&prev_idx) = seen_calls.get(&key) {
                        let shown = view.get(prev_idx).and_then(|v| v.get("content")).and_then(Value::as_str).unwrap_or("");
                        if shown == crate::CLEARED || shown.starts_with("[cleared ") {
                            st.reref_after_clear += 1;
                            st.reref_tokens_after_clear += cleared.get(&prev_idx).copied().unwrap_or(0);
                            reref_set.insert(prev_idx);
                        }
                    }
                }
            }
        }
        // remember the result index for each call key
        if let Some(c) = call_by_idx.get(&i) {
            seen_calls.insert((c.name.clone(), c.args_hash), i);
        }
        log.push(m.clone());
    }
    st.cost = prov.cost;
    st.cached_tokens = prov.cached_tokens;
    st.uncached_tokens = prov.uncached_tokens;
    st.cleared_results = cleared.len();
    st.reref_results = reref_set.len();
    st
}

#[derive(Debug, Clone, Default)]
pub struct RouteStats {
    pub steps: usize,
    pub escalations: usize,
    pub first_escalation_step: Option<usize>,
    /// Share of tool events the router would have run on the strong model.
    pub strong_share: f64,
}

/// Run the stuck router over the real tool-event stream.
pub fn route_trace(tr: &Trace, cfg: &StuckCfg) -> RouteStats {
    let mut r = Router::new(cfg.clone());
    let mut s = RouteStats { steps: tr.calls.len(), ..Default::default() };
    let mut strong = 0usize;
    for (i, c) in tr.calls.iter().enumerate() {
        let before = r.escalations;
        let tier = r.observe(Ev { tool: h64(&c.name) as u32, args_hash: c.args_hash, outcome: if c.is_error { Outcome::Err(c.err_hash) } else { Outcome::Ok }, edit: None });
        if r.escalations > before && s.first_escalation_step.is_none() {
            s.first_escalation_step = Some(i);
        }
        if tier == Tier::Strong {
            strong += 1;
        }
    }
    s.escalations = r.escalations;
    s.strong_share = if s.steps > 0 { strong as f64 / s.steps as f64 } else { 0.0 };
    s
}

/// Calibration of the token estimator: modelled total input tokens (sum over requests, no caching) vs the
/// provider-reported input + cache_read tokens from `usage` events. Returns None without usage events.
pub fn calibration(tr: &Trace, prefix_tokens: usize) -> Option<(usize, u64, f64)> {
    if tr.usage.is_empty() {
        return None;
    }
    let modelled: usize = tr.requests.iter().map(|&n| tr.msgs[..n].iter().map(msg_tokens).sum::<usize>() + prefix_tokens).sum();
    let actual: u64 = tr.usage.iter().map(|u| u.input + u.cache_read).sum();
    if actual == 0 {
        return None;
    }
    Some((modelled, actual, modelled as f64 / actual as f64))
}

pub fn raw_tokens(tr: &Trace) -> usize {
    tr.msgs.iter().map(|m| est_tokens(m.get("content").and_then(Value::as_str).unwrap_or(""))).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cscontext::CostAwareCfg;

    fn fixture() -> (String, String) {
        fixture_n(14)
    }

    fn fixture_n(n: usize) -> (String, String) {
        let mut m = vec![];
        m.push(json!({"id":"m0","role":"user","parts":[{"type":"text","text":"fix the bug"}],"ts":1}));
        for i in 0..n {
            let path = if i % 5 == 4 { "src/a.rs".to_string() } else { format!("src/f{i}.rs") };
            m.push(json!({"id":format!("a{i}"),"role":"assistant","parts":[{"type":"text","text":"reading"},{"type":"toolCall","id":format!("c{i}"),"name":"Read","input":{"path":path}}],"ts":2}));
            let out = format!("// file {i}\n{}", "let x = 1;\n".repeat(900));
            m.push(json!({"id":format!("t{i}"),"role":"tool","parts":[{"type":"toolResult","id":format!("c{i}"),"name":"Read","output":out,"isError":false}],"ts":3}));
        }
        m.push(json!({"id":"af","role":"assistant","parts":[{"type":"text","text":"done"}],"ts":4}));
        let mut s: String = m.iter().map(|v| v.to_string() + "\n").collect();
        s.push_str("{\"id\":\"torn"); // torn last line is skipped
        let ev = format!("{}\n{}\n", json!({"seq":1,"ts":1,"type":"usage","data":{"usage":{"inputTokens":100,"outputTokens":10,"cacheReadTokens":900}}}), json!({"seq":2,"ts":2,"type":"other","data":{}}));
        (s, ev)
    }

    #[test]
    fn parses_messages_calls_and_usage() {
        let (m, e) = fixture();
        let t = parse(&m, Some(&e)).unwrap();
        assert_eq!(t.requests.len(), 15);
        assert_eq!(t.calls.len(), 14);
        assert_eq!(t.usage.len(), 1);
        assert_eq!(t.usage[0].cache_read, 900);
        assert_eq!(t.msgs[0]["role"], "user");
        assert!(t.msgs[1]["tool_calls"].is_array());
        // identical read of src/a.rs repeats with same args hash
        let a: Vec<_> = t.calls.iter().filter(|c| c.args_hash == t.calls[4].args_hash).collect();
        assert_eq!(a.len(), 2);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse("not json\n", None).is_err());
        assert!(parse("{\"role\":\"user\",\"parts\":[]}\n", None).is_err());
    }

    #[test]
    fn replay_short_and_long_trace() {
        let p = Pricing::default();
        let cfg = CostAwareCfg { keep_recent: 4, ..Default::default() };
        // short trace: clearing rarely pays; the gate must not lose more than a few percent
        let (m, _) = fixture();
        let t = parse(&m, None).unwrap();
        let none = replay_trace(&t, &Policy::None, p, 6000);
        let ca = replay_trace(&t, &Policy::CostAware(cfg.clone()), p, 6000);
        let eager = replay_trace(&t, &Policy::Eager { keep: 4 }, p, 6000);
        assert_eq!(none.requests, 15);
        assert!(ca.cost < none.cost * 1.05, "{} {}", ca.cost, none.cost);
        assert!(eager.cost > ca.cost);
        assert_eq!(none.reref_after_clear, 0);
        // long trace: cost-aware must win clearly
        let (m, _) = fixture_n(60);
        let t = parse(&m, None).unwrap();
        let none = replay_trace(&t, &Policy::None, p, 6000);
        let ca = replay_trace(&t, &Policy::CostAware(cfg), p, 6000);
        assert!(ca.cost < none.cost * 0.9, "{} {}", ca.cost, none.cost);
        assert!(ca.final_ctx < none.final_ctx);
    }

    #[test]
    fn reref_is_counted_when_cleared_result_is_read_again() {
        let (m, _) = fixture();
        let t = parse(&m, None).unwrap();
        let e = replay_trace(&t, &Policy::Eager { keep: 2 }, Pricing::default(), 0);
        assert!(e.reref_after_clear >= 1, "{e:?}");
        assert!(e.cleared_results >= e.reref_results && e.reref_results >= 1, "{e:?}");
        assert!(e.reref_tokens_after_clear > 0, "{e:?}");
        let n = replay_trace(&t, &Policy::None, Pricing::default(), 0);
        assert_eq!((n.cleared_results, n.reref_results, n.reref_tokens_after_clear), (0, 0, 0), "{n:?}");
    }

    #[test]
    fn router_sees_repeats_in_real_events() {
        let mut m = vec![json!({"role":"user","parts":[{"type":"text","text":"go"}],"ts":1})];
        for i in 0..5 {
            m.push(json!({"role":"assistant","parts":[{"type":"toolCall","id":format!("c{i}"),"name":"Bash","input":{"command":"cargo test"}}],"ts":2}));
            m.push(json!({"role":"tool","parts":[{"type":"toolResult","id":format!("c{i}"),"name":"Bash","output":"error[E0308]: mismatched types 12","isError":true}],"ts":3}));
        }
        let s: String = m.iter().map(|v| v.to_string() + "\n").collect();
        let t = parse(&s, None).unwrap();
        let r = route_trace(&t, &StuckCfg::default());
        assert!(r.escalations >= 1 && r.first_escalation_step == Some(2), "{r:?}");
    }

    #[test]
    fn calibration_ratio() {
        let (m, e) = fixture();
        let t = parse(&m, Some(&e)).unwrap();
        let (modelled, actual, ratio) = calibration(&t, 0).unwrap();
        assert!(modelled > 0 && actual == 1000 && ratio > 0.0);
    }

    #[test]
    fn dedup_replaces_identical_results_only() {
        let big = "line of code\n".repeat(300);
        let mut m = vec![
            json!({"role":"user","content":"go"}),
            json!({"role":"tool","content":big.clone()}),
            json!({"role":"tool","content":"short"}),
            json!({"role":"tool","content":"short"}),
            json!({"role":"tool","content":format!("{big}x")}),
            json!({"role":"tool","content":big.clone()}),
        ];
        let (n, removed) = dedup_tool_results(&mut m, 50);
        assert_eq!(n, 1);
        assert!(removed > 500);
        assert_eq!(m[1]["content"], json!(big));
        assert_eq!(m[3]["content"], "short");
        assert!(m[5]["content"].as_str().unwrap().starts_with("[identical to the result of message 1"));
        // deterministic
        let mut m2 = vec![m[0].clone(), json!({"role":"tool","content":big.clone()}), json!({"role":"tool","content":big})];
        let mut m3 = m2.clone();
        dedup_tool_results(&mut m2, 50);
        dedup_tool_results(&mut m3, 50);
        assert_eq!(m2, m3);
    }
}
