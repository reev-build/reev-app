use reev_context::cscontext::*;
fn main() {
    let p = Pricing::default();
    let seeds: Vec<u64> = (1..=20).collect();
    println!("| p_ref | big_frac | turns | policy | mean cost (rel. none) | cached share | refetches/session | peak ctx tok |");
    println!("|---|---|---|---|---|---|---|---|");
    for &(p_ref, big, turns) in &[(0.05, 0.35, 80usize), (0.15, 0.35, 80), (0.30, 0.35, 80), (0.15, 0.10, 80), (0.15, 0.35, 200)] {
        let pols = vec![
            Policy::None,
            Policy::Eager { keep: 6 },
            Policy::Batch { window: 128_000, trigger: 0.6, keep: 6 },
            Policy::CostAware(CostAwareCfg::default()),
        ];
        let mut base = 0.0;
        for pol in &pols {
            let (mut c, mut cached, mut tot, mut rf, mut pk) = (0.0, 0usize, 0usize, 0usize, 0usize);
            for &s in &seeds {
                let spec = SessionSpec { turns, seed: s, p_ref, big_frac: big, ..Default::default() };
                let st = replay(&spec, pol, p);
                c += st.cost; cached += st.cached_tokens; tot += st.cached_tokens + st.uncached_tokens; rf += st.refetches; pk = pk.max(st.peak_ctx);
            }
            let n = seeds.len() as f64;
            if matches!(pol, Policy::None) { base = c / n; }
            println!("| {p_ref} | {big} | {turns} | {} | {:.3} | {:.1}% | {:.1} | {} |", pol.name(), (c / n) / base, 100.0 * cached as f64 / tot as f64, rf as f64 / n, pk);
        }
    }
}
