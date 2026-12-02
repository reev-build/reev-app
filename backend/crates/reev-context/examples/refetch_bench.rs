//! cargo run --release -p reev-context --example refetch_bench -- <session_dir>...
//! Quality risk of clearing: how often the agent re-fetches a tool result the policy cleared. Detection is
//! counterfactual-free: a re-read that really happened in the trace counts when the policy had cleared the
//! earlier identical result from the view at that moment. No idle gaps, so the expiry rule never fires and the
//! two gate variants differ only by input clearing.
use reev_context::harness::*;
use reev_context::trace::parse;
use std::collections::HashMap;
use std::path::Path;

#[derive(Default)]
struct Agg {
    rel: f64,
    n: usize,
    cleared: usize,
    reread: usize,
    retokens: usize,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: refetch_bench <session_dir>...");
        std::process::exit(2);
    }
    println!("| session | strategy | cost vs none | cleared results | re-read after clear | re-read share | re-read tokens |");
    println!("|---|---|---|---|---|---|---|");
    let mut agg: HashMap<String, Agg> = HashMap::new();
    for a in &args {
        let p = Path::new(a);
        let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let Ok(m) = std::fs::read_to_string(p.join("messages.jsonl")) else { eprintln!("skip {a}: no messages.jsonl"); continue };
        let tr = match parse(&m, None) { Ok(t) => t, Err(e) => { eprintln!("skip {a}: {e}"); continue } };
        let setup = Setup { gaps_s: vec![], ..Setup::assumed(tr.requests.len(), 0.0, 1) };
        let outs = compare(&tr, &setup, &standard_strategies(&setup));
        for o in &outs {
            let share = if o.cleared_results > 0 { o.reref_results as f64 / o.cleared_results as f64 } else { 0.0 };
            println!("| {} | {} | {:.3} | {} | {} | {:.1}% | {} |", name, o.name, o.rel, o.cleared_results, o.reref_results, 100.0 * share, o.reref_tokens_after_clear);
            let e = agg.entry(o.name.clone()).or_default();
            e.rel += o.rel;
            e.n += 1;
            e.cleared += o.cleared_results;
            e.reread += o.reref_results;
            e.retokens += o.reref_tokens_after_clear;
        }
    }
    println!("\naggregate over sessions:");
    println!("| strategy | mean cost vs none | cleared results | re-read after clear | re-read share | re-read tokens |");
    println!("|---|---|---|---|---|---|");
    for name in ["none", "eager", "batch", "gate", "gate+inputs", "gate+inputs+expiry"] {
        if let Some(e) = agg.get(name) {
            let share = if e.cleared > 0 { e.reread as f64 / e.cleared as f64 } else { 0.0 };
            println!("| {} | {:.3} | {} | {} | {:.1}% | {} |", name, e.rel / e.n.max(1) as f64, e.cleared, e.reread, 100.0 * share, e.retokens);
        }
    }
}
