//! Prefix-stability benchmark: replay synthetic coding sessions under each context policy with the
//! mock prefix-cache provider and print markdown tables. Policies: none, naive summarizing
//! compaction (classic baseline, rewrites history), eager truncation, REEV batch clearing, and
//! cost-aware clearing. Deterministic: fixed seeds, no network, no model key.
//!
//!   cargo run -p reev-context --example prefix_bench --release
use reev_context::cscontext::*;

fn run(spec: &SessionSpec, policy: &Policy, pricing: Pricing, seeds: &[u64]) -> Stats {
    let mut acc = Stats::default();
    for &s in seeds {
        let st = replay(&SessionSpec { seed: s, ..spec.clone() }, policy, pricing);
        acc.cost += st.cost;
        acc.cached_tokens += st.cached_tokens;
        acc.uncached_tokens += st.uncached_tokens;
        acc.refetches += st.refetches;
        acc.refetch_tokens += st.refetch_tokens;
        acc.peak_ctx = acc.peak_ctx.max(st.peak_ctx);
        acc.compactions += st.compactions;
        acc.compaction_tokens += st.compaction_tokens;
    }
    let n = seeds.len();
    Stats {
        cost: acc.cost / n as f64,
        cached_tokens: acc.cached_tokens / n,
        uncached_tokens: acc.uncached_tokens / n,
        refetches: acc.refetches / n,
        refetch_tokens: acc.refetch_tokens / n,
        peak_ctx: acc.peak_ctx,
        compactions: acc.compactions,
        compaction_tokens: acc.compaction_tokens / n,
    }
}

fn table(name: &str, spec: &SessionSpec, policies: &[Policy], pricing: Pricing, seeds: &[u64]) {
    println!("\n### {name}\n");
    println!("| policy | compactions | compaction tokens | cache-hit % | billed tokens/turn | refetches | peak ctx | session cost |");
    println!("|---|---|---|---|---|---|---|---|");
    for p in policies {
        let st = run(spec, p, pricing, seeds);
        let billed = st.cached_tokens + st.uncached_tokens;
        let hit = 100.0 * st.cached_tokens as f64 / billed.max(1) as f64;
        // Compaction input is billed at plain input price (no cache assumption either way).
        let cost = st.cost + st.compaction_tokens as f64 * pricing.input;
        println!(
            "| {} | {:.1} | {} | {:.1} | {} | {} | {} | {:.1} |",
            p.name(),
            st.compactions as f64 / seeds.len() as f64,
            st.compaction_tokens,
            hit,
            billed / spec.turns.max(1),
            st.refetches,
            st.peak_ctx,
            cost
        );
    }
}

fn main() {
    let pricing = Pricing::default();
    let seeds: Vec<u64> = (1..=5).collect();
    let policies = vec![
        Policy::None,
        Policy::NaiveCompact { window: 128_000, trigger: 0.8, keep_recent: 8 },
        Policy::Eager { keep: 6 },
        Policy::Batch { window: 128_000, trigger: 0.8, keep: 6 },
        Policy::CostAware(CostAwareCfg::default()),
    ];

    table(
        "W1 standard session (80 turns, p_ref 0.15, writes 30%)",
        &SessionSpec { write_frac: 0.3, ..Default::default() },
        &policies,
        pricing,
        &seeds,
    );
    table(
        "W2 reference-heavy (80 turns, p_ref 0.40, writes 30%)",
        &SessionSpec { p_ref: 0.40, write_frac: 0.3, ..Default::default() },
        &policies,
        pricing,
        &seeds,
    );
    table(
        "W3 long haul (200 turns, p_ref 0.15, writes 30%)",
        &SessionSpec { turns: 200, write_frac: 0.3, ..Default::default() },
        &policies,
        pricing,
        &seeds,
    );

    // Tight-window regime: a small context budget forces the difference into the open.
    let tight = vec![
        Policy::None,
        Policy::NaiveCompact { window: 32_000, trigger: 0.8, keep_recent: 8 },
        Policy::Eager { keep: 6 },
        Policy::Batch { window: 32_000, trigger: 0.8, keep: 6 },
        Policy::CostAware(CostAwareCfg { window: 32_000, ..Default::default() }),
    ];
    table(
        "W4 tight window (80 turns, 32k context budget)",
        &SessionSpec { write_frac: 0.3, ..Default::default() },
        &tight,
        pricing,
        &seeds,
    );
}
