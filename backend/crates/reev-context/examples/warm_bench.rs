//! cargo run --release -p reev-context --example warm_bench -- <session_dir>...
//! Compares cache keep-alive options with the same sessions and idle gaps: 5m cache alone, 5m + warming pings,
//! 1h cache; each with no clearing and with the gate (+inputs, +expiry rule).
use reev_context::cscontext::*;
use reev_context::harness::*;
use reev_context::trace::*;
use std::path::Path;
fn main() {
    let trs: Vec<Trace> = std::env::args().skip(1).filter_map(|a| std::fs::read_to_string(Path::new(&a).join("messages.jsonl")).ok()).filter_map(|t| parse(&t, None).ok()).collect();
    println!("| idle range | p_idle | keep-alive | no clearing | gate+inputs+expiry |");
    println!("|---|---|---|---|---|");
    for &(lo, hi, label) in &[(360.0, 10_800.0, "6 min - 3 h"), (120.0, 1200.0, "2 - 20 min")] {
        for &p_idle in &[0.05, 0.15, 0.30] {
            let opts: [(&str, f64, f64, u32); 4] = [("5m", 300.0, 1.25, 0), ("5m + 2 pings", 300.0, 1.25, 2), ("5m + 4 pings", 300.0, 1.25, 4), ("1h", 3600.0, 2.0, 0)];
            let mut base = 0.0;
            let mut rows = vec![];
            for (name, ttl, wr, pings) in opts {
                let (mut none, mut gate) = (0.0, 0.0);
                for (k, tr) in trs.iter().enumerate() {
                    let n = tr.requests.len() + 1;
                    let mut s = Setup::assumed(tr.requests.len(), p_idle, 100 + k as u64);
                    s.gaps_s = gen_gaps_range(n, p_idle, 100 + k as u64, lo, hi);
                    s.pricing = Pricing { input: 1.0, cache_write: wr, cache_read: 0.1 };
                    s.ttl_s = ttl;
                    s.max_pings = pings;
                    let st = standard_strategies(&s);
                    let pick = |nm: &str| st.iter().filter(|x| x.name == nm).cloned().collect::<Vec<_>>();
                    none += compare(tr, &s, &pick("none"))[0].cost;
                    gate += compare(tr, &s, &pick("gate+inputs+expiry"))[0].cost;
                }
                if name == "5m" { base = none; }
                rows.push((name, none, gate));
            }
            for (name, a, b) in rows {
                println!("| {label} | {p_idle} | {name} | {:.3} | {:.3} |", a / base, b / base);
            }
        }
    }
}
