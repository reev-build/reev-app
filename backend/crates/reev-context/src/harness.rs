//! Offline strategy comparison: replay one session through several context policies with the same prices and
//! the same idle gaps, and rank them by cost. Input is a parsed trace (`trace::parse`) and optionally real gaps
//! (`recorder::gaps_from_log`). No model calls.
use crate::cscontext::{CostAwareCfg, Policy, Pricing};
use crate::trace::{gen_gaps, replay_trace_ex, Gaps, Trace};

#[derive(Clone, Debug)]
pub struct Strategy {
    pub name: String,
    pub policy: Policy,
    /// The gate knows about cache expiry (only matters for cost-aware policies).
    pub ttl_aware: bool,
}

#[derive(Clone, Debug)]
pub struct Outcome {
    pub name: String,
    pub cost: f64,
    /// Cost divided by the cost of the "none" strategy.
    pub rel: f64,
    pub cached_share: f64,
    pub peak_ctx: usize,
    pub final_ctx: usize,
    pub reref_after_clear: usize,
    pub cleared_results: usize,
    pub reref_results: usize,
    pub reref_tokens_after_clear: usize,
}

#[derive(Clone, Debug)]
pub struct Setup {
    pub pricing: Pricing,
    /// Fixed system+tools prefix tokens.
    pub prefix_tokens: usize,
    pub ttl_s: f64,
    /// Idle gap before each request, seconds. Shorter lists are cycled; empty means no idle gaps.
    pub gaps_s: Vec<f64>,
    pub keep_recent: usize,
    /// Cache warming pings (see reev-agent-models warm.rs): fraction of TTL and maximum count; 0 pings = off.
    pub ping_at: f64,
    pub max_pings: u32,
}

impl Setup {
    /// Defaults: 0.1x reads, 1.25x writes, 5 minute TTL, 6000 prefix tokens, gaps from the assumed phone model.
    pub fn assumed(requests: usize, p_idle: f64, seed: u64) -> Setup {
        Setup { pricing: Pricing::default(), prefix_tokens: 6000, ttl_s: 300.0, gaps_s: gen_gaps(requests + 1, p_idle, seed), keep_recent: 5, ping_at: 0.9, max_pings: 0 }
    }
}

/// The standard strategy list. The gate gets the real prices (a gate tuned for other prices can lose).
pub fn standard_strategies(setup: &Setup) -> Vec<Strategy> {
    let cfg = |inputs: bool| CostAwareCfg { keep_recent: setup.keep_recent, clear_inputs: inputs, pricing: setup.pricing, ..Default::default() };
    vec![
        Strategy { name: "none".into(), policy: Policy::None, ttl_aware: false },
        Strategy { name: "eager".into(), policy: Policy::Eager { keep: setup.keep_recent }, ttl_aware: false },
        Strategy { name: "batch".into(), policy: Policy::Batch { window: 128_000, trigger: 0.6, keep: setup.keep_recent }, ttl_aware: false },
        Strategy { name: "gate".into(), policy: Policy::CostAware(cfg(false)), ttl_aware: false },
        Strategy { name: "gate+inputs".into(), policy: Policy::CostAware(cfg(true)), ttl_aware: false },
        Strategy { name: "gate+inputs+expiry".into(), policy: Policy::CostAware(cfg(true)), ttl_aware: true },
        Strategy { name: "gate+inputs+risk".into(), policy: Policy::CostAware(CostAwareCfg { risk_aware: true, ..cfg(true) }), ttl_aware: false },
    ]
}

pub fn compare(tr: &Trace, setup: &Setup, strategies: &[Strategy]) -> Vec<Outcome> {
    let n = tr.requests.len() + 1;
    let gaps: Vec<f64> = if setup.gaps_s.is_empty() { vec![0.0; n] } else { (0..n).map(|i| setup.gaps_s[i % setup.gaps_s.len()]).collect() };
    let mut outs: Vec<Outcome> = strategies
        .iter()
        .map(|s| {
            let g = Gaps { ping_at: setup.ping_at, max_pings: setup.max_pings, ..Gaps::new(&gaps, setup.ttl_s, s.ttl_aware) };
            let st = replay_trace_ex(tr, &s.policy, setup.pricing, setup.prefix_tokens, Some(&g));
            let tot = (st.cached_tokens + st.uncached_tokens).max(1);
            Outcome { name: s.name.clone(), cost: st.cost, rel: 0.0, cached_share: st.cached_tokens as f64 / tot as f64, peak_ctx: st.peak_ctx, final_ctx: st.final_ctx, reref_after_clear: st.reref_after_clear, cleared_results: st.cleared_results, reref_results: st.reref_results, reref_tokens_after_clear: st.reref_tokens_after_clear }
        })
        .collect();
    let base = outs.iter().find(|o| o.name == "none").map(|o| o.cost).unwrap_or_else(|| outs[0].cost).max(1e-9);
    for o in outs.iter_mut() {
        o.rel = o.cost / base;
    }
    outs
}

/// Name of the cheapest strategy. Ties go to the earlier (simpler) one in the list.
pub fn best(outs: &[Outcome]) -> &Outcome {
    outs.iter().fold(&outs[0], |b, o| if o.cost < b.cost - 1e-9 { o } else { b })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::parse;
    use serde_json::json;

    fn session(turns: usize, big: usize) -> Trace {
        let mut lines = vec![json!({"role":"user","parts":[{"type":"text","text":"go"}]}).to_string()];
        for i in 0..turns {
            let id = format!("c{i}");
            lines.push(json!({"role":"assistant","parts":[{"type":"text","text":format!("step {i}")},{"type":"toolCall","id":id,"name":"read_file","input":{"path":format!("f{i}.rs")}}]}).to_string());
            lines.push(json!({"role":"tool","parts":[{"type":"toolResult","id":id,"name":"read_file","output":"let x = 1;\n".repeat(big)}]}).to_string());
        }
        lines.push(json!({"role":"assistant","parts":[{"type":"text","text":"done"}]}).to_string());
        parse(&lines.join("\n"), None).unwrap()
    }

    #[test]
    fn deterministic_and_none_is_baseline() {
        let tr = session(30, 400);
        let s = Setup::assumed(tr.requests.len(), 0.1, 5);
        let a = compare(&tr, &s, &standard_strategies(&s));
        let b = compare(&tr, &s, &standard_strategies(&s));
        assert_eq!(a.len(), 7);
        assert!((a[0].rel - 1.0).abs() < 1e-12);
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(x.cost, y.cost);
        }
    }

    #[test]
    fn gate_beats_eager_and_none_on_long_big_sessions() {
        let tr = session(80, 500);
        let s = Setup { gaps_s: vec![10.0], ..Setup::assumed(tr.requests.len(), 0.0, 1) };
        let o = compare(&tr, &s, &standard_strategies(&s));
        let get = |n: &str| o.iter().find(|x| x.name == n).unwrap().rel;
        assert!(get("gate") < 1.0, "gate {}", get("gate"));
        assert!(get("eager") > get("gate"));
        assert_ne!(best(&o).name, "none");
    }

    #[test]
    fn expiry_rule_helps_when_the_user_is_often_away() {
        let tr = session(60, 500);
        let s = Setup { gaps_s: vec![10.0, 10.0, 900.0, 10.0], ..Setup::assumed(tr.requests.len(), 0.0, 1) };
        let o = compare(&tr, &s, &standard_strategies(&s));
        let get = |n: &str| o.iter().find(|x| x.name == n).unwrap().cost;
        assert!(get("gate+inputs+expiry") < get("gate+inputs"), "{} !< {}", get("gate+inputs+expiry"), get("gate+inputs"));
    }

    #[test]
    fn short_gap_list_is_cycled_and_empty_means_no_idle() {
        let tr = session(20, 300);
        let s0 = Setup { gaps_s: vec![], ..Setup::assumed(tr.requests.len(), 0.0, 1) };
        let s1 = Setup { gaps_s: vec![5.0], ..s0.clone() };
        let a = compare(&tr, &s0, &standard_strategies(&s0));
        let b = compare(&tr, &s1, &standard_strategies(&s1));
        assert_eq!(a[0].cost, b[0].cost);
    }
}
