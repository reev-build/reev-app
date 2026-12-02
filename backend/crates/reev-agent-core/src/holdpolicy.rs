//! Hold-vs-apply policy for a late tool-set change (paper v11 sec 4.32). Opt-in: `EngineConfig.hold_policy`.
//! Applying rewrites the cached prefix once (cost ~ ctx * (CW - CR)); holding costs one wasted request per time
//! the model asks for a held tool. Units follow `hold_policy_sim.py` (CR 0.1, CW 1.25, error text 1500, output 400 x 5).
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct HoldPolicy {
    /// Apply at once when the context is below this many tokens (the rewrite is cheap).
    pub apply_below_tokens: usize,
}
impl Default for HoldPolicy {
    fn default() -> Self {
        Self { apply_below_tokens: 20_000 }
    }
}

const CR: f64 = 0.1;
const CW: f64 = 1.25;

/// Cost of rewriting the prefix now.
pub fn apply_cost(ctx: usize) -> f64 {
    ctx as f64 * (CW - CR)
}
/// Cost of one wasted request caused by asking for a held tool.
pub fn want_cost(ctx: usize) -> f64 {
    ctx as f64 * CR + 1500.0 * CW + 400.0 * 5.0
}
/// Wants after which applying is cheaper than holding (the sim's break-even), at least 1.
pub fn wants_to_apply(ctx: usize) -> u32 {
    ((apply_cost(ctx) / want_cost(ctx)).ceil() as u32).max(1)
}

/// Counters the sim can be wired to (all per session, since it started).
#[derive(Debug, Default, Clone)]
pub struct HoldStats {
    /// tool-set changes held (a new held set, not each step)
    pub held: u64,
    /// changes applied because the context was small
    pub applied_small_ctx: u64,
    /// changes applied because the model asked for a held tool often enough
    pub applied_wanted: u64,
    /// changes that went in with a cold cache / compaction / forced rewrite (free)
    pub applied_free: u64,
    /// requests wasted on "tool not available yet"
    pub wasted_requests: u64,
    /// sum of context tokens at each wasted request (for cost = wasted * want_cost)
    pub wasted_ctx_tokens: u64,
}

#[derive(Debug, Default)]
pub struct HoldState {
    pub wants: HashMap<String, u32>,
    pub stats: HoldStats,
    pub last_held: Vec<String>,
}
