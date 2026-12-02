use reev_context::cscontext::*;
fn main() {
    let p = Pricing::default();
    println!("| write_frac | turns | policy | mean cost (rel. none) | refetches/session | peak ctx tok |");
    println!("|---|---|---|---|---|---|");
    for &(wf, turns) in &[(0.0, 80usize), (0.15, 80), (0.30, 80), (0.30, 200)] {
        let mut off = CostAwareCfg::default();
        off.clear_inputs = false;
        let pols: Vec<(&str, Policy)> = vec![("none", Policy::None), ("eager", Policy::Eager { keep: 6 }), ("cost-aware (results only)", Policy::CostAware(off)), ("cost-aware (+inputs)", Policy::CostAware(CostAwareCfg::default()))];
        let mut base = 0.0;
        for (name, pol) in &pols {
            let (mut c, mut rf, mut pk) = (0.0, 0usize, 0usize);
            for s in 1..=20u64 {
                let spec = SessionSpec { turns, seed: s, write_frac: wf, ..Default::default() };
                let st = replay(&spec, pol, p);
                c += st.cost; rf += st.refetches; pk = pk.max(st.peak_ctx);
            }
            if *name == "none" { base = c / 20.0; }
            println!("| {wf} | {turns} | {name} | {:.3} | {:.1} | {pk} |", (c / 20.0) / base, rf as f64 / 20.0);
        }
    }
}
