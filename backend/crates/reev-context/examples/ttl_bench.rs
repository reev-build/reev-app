//! cargo run --release -p reev-context --example ttl_bench -- <session_dir>...
use reev_context::cscontext::*;
use reev_context::trace::*;
use std::path::Path;
fn main() {
    let dirs: Vec<String> = std::env::args().skip(1).collect();
    let trs: Vec<Trace> = dirs.iter().filter_map(|a| std::fs::read_to_string(Path::new(a).join("messages.jsonl")).ok()).filter_map(|t| parse(&t, None).ok()).collect();
    let gate = Policy::CostAware(CostAwareCfg { keep_recent: 5, ..Default::default() });
    println!("| p_idle | TTL tier | policy | mean cost vs (none, 5m tier, same gaps) |");
    println!("|---|---|---|---|");
    for &p_idle in &[0.0, 0.05, 0.15, 0.30] {
        let mut rows: Vec<(String, f64)> = vec![];
        let mut base = 0.0;
        for (tier, ttl, wr) in [("5m", 300.0, 1.25), ("1h", 3600.0, 2.0)] {
            let pr = Pricing { input: 1.0, cache_write: wr, cache_read: 0.1 };
            for (name, pol, aware) in [("none", Policy::None, false), ("gate", gate.clone(), false), ("gate + expiry rule", gate.clone(), true)] {
                let mut tot = 0.0;
                for (k, tr) in trs.iter().enumerate() {
                    let gaps = gen_gaps(tr.requests.len() + 1, p_idle, 100 + k as u64);
                    let g = Gaps::new(&gaps, ttl, aware);
                    tot += replay_trace_ex(tr, &pol, pr, 6000, Some(&g)).cost;
                }
                if tier == "5m" && name == "none" { base = tot; }
                rows.push((format!("| {p_idle} | {tier} | {name} |"), tot));
            }
        }
        for (l, c) in rows { println!("{l} {:.3} |", c / base); }
    }
}
