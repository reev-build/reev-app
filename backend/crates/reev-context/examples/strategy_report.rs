//! cargo run --release -p reev-context --example strategy_report -- [--gaps recorder.jsonl] [--p-idle 0.15] <session_dir>...
//! Replays each session (messages.jsonl, optional events.jsonl) through the standard strategies with the same
//! prices and idle gaps, and prints a table and the cheapest strategy. Gaps: real ones from a recorder log if given,
//! otherwise the assumed phone model with --p-idle (default 0.15).
use reev_context::harness::*;
use reev_context::recorder::gaps_from_log;
use reev_context::trace::parse;
use std::path::Path;
fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut gaps_log: Option<String> = None;
    let mut p_idle = 0.15;
    let mut dirs = vec![];
    while !args.is_empty() {
        let a = args.remove(0);
        match a.as_str() {
            "--gaps" => gaps_log = Some(args.remove(0)),
            "--p-idle" => p_idle = args.remove(0).parse().expect("p-idle is a number"),
            _ => dirs.push(a),
        }
    }
    let real: Option<Vec<f64>> = gaps_log.map(|p| gaps_from_log(&std::fs::read_to_string(p).expect("cannot read gaps log")));
    println!("gaps: {}", if real.is_some() { "REAL (recorder log, cycled over requests)" } else { "ASSUMED phone model" });
    println!("\n| session | requests | strategy | cost vs none | cached share | peak ctx | re-read after clear |\n|---|---|---|---|---|---|---|");
    let mut wins: std::collections::BTreeMap<String, usize> = Default::default();
    for (k, d) in dirs.iter().enumerate() {
        let p = Path::new(d);
        let Ok(m) = std::fs::read_to_string(p.join("messages.jsonl")) else { eprintln!("skip {d}"); continue };
        let Ok(tr) = parse(&m, std::fs::read_to_string(p.join("events.jsonl")).ok().as_deref()) else { continue };
        let mut s = Setup::assumed(tr.requests.len(), p_idle, 100 + k as u64);
        if let Some(g) = &real {
            s.gaps_s = g.clone();
        }
        let outs = compare(&tr, &s, &standard_strategies(&s));
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        for o in &outs {
            println!("| {name} | {} | {} | {:.3} | {:.1}% | {} | {} |", tr.requests.len(), o.name, o.rel, 100.0 * o.cached_share, o.peak_ctx, o.reref_after_clear);
        }
        *wins.entry(best(&outs).name.clone()).or_default() += 1;
    }
    println!("\ncheapest strategy per session: {:?}", wins);
}
