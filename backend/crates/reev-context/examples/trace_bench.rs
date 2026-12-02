//! cargo run --release -p reev-context --example trace_bench -- <session_dir_or_messages.jsonl>...
//! A session dir contains messages.jsonl and optionally events.jsonl (REEV FileStore layout).
use reev_context::cscontext::*;
use reev_context::router::StuckCfg;
use reev_context::trace::*;
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: trace_bench <session_dir|messages.jsonl>...");
        std::process::exit(2);
    }
    let p = Pricing::default();
    let prefix: usize = std::env::var("REEV_PREFIX_TOKENS").ok().and_then(|s| s.parse().ok()).unwrap_or(6000);
    println!("| session | requests | tool calls | raw msg tokens | policy | cost vs none | cached share | final ctx | peak ctx | re-read after clear |");
    println!("|---|---|---|---|---|---|---|---|---|---|");
    let mut notes = vec![];
    for a in &args {
        let path = Path::new(a);
        let (mp, ep) = if path.is_dir() { (path.join("messages.jsonl"), path.join("events.jsonl")) } else { (path.to_path_buf(), path.with_file_name("events.jsonl")) };
        let Ok(mtxt) = std::fs::read_to_string(&mp) else { eprintln!("skip {a}: cannot read {}", mp.display()); continue };
        let etxt = std::fs::read_to_string(&ep).ok();
        let tr = match parse(&mtxt, etxt.as_deref()) { Ok(t) => t, Err(e) => { eprintln!("skip {a}: {e}"); continue } };
        let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let pols = [
            Policy::None,
            Policy::Eager { keep: 5 },
            Policy::Batch { window: 128_000, trigger: 0.6, keep: 5 },
            Policy::CostAware(CostAwareCfg { keep_recent: 5, clear_inputs: false, ..Default::default() }),
            Policy::CostAware(CostAwareCfg { keep_recent: 5, ..Default::default() }),
        ];
        let mut base = 0.0;
        for pol in &pols {
            let s = replay_trace(&tr, pol, p, prefix);
            if matches!(pol, Policy::None) { base = s.cost; }
            let tot = (s.cached_tokens + s.uncached_tokens).max(1);
            println!("| {} | {} | {} | {} | {} | {:.3} | {:.1}% | {} | {} | {} |", name, s.requests, tr.calls.len(), raw_tokens(&tr), pol.name(), s.cost / base, 100.0 * s.cached_tokens as f64 / tot as f64, s.final_ctx, s.peak_ctx, s.reref_after_clear);
        }
        let r = route_trace(&tr, &StuckCfg::default());
        notes.push(format!("- {name}: stuck router would escalate {} time(s), first at tool call {:?} of {}, strong share {:.0}%", r.escalations, r.first_escalation_step, r.steps, 100.0 * r.strong_share));
        if let Some((m, a, ratio)) = calibration(&tr, prefix) {
            notes.push(format!("- {name}: token estimator calibration: modelled {m} vs provider-reported {a} input+cache_read tokens (ratio {ratio:.2})"));
        }
    }
    println!("\n{}", notes.join("\n"));
}
