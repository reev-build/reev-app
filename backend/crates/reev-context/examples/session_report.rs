//! cargo run --release -p reev-context --example session_report -- <recorder.jsonl>
//! Prints the numbers the research assumed, from a real recorded session.
use reev_context::recorder::*;
fn main() {
    let path = std::env::args().nth(1).expect("usage: session_report <recorder.jsonl>");
    let s = summarize(&std::fs::read_to_string(path).expect("cannot read log"));
    println!("requests {} (side {}), tool calls {}", s.requests, s.side_requests, s.tool_calls);
    println!("idle gaps: p50 {:.0}s, p90 {:.0}s, p99 {:.0}s, share above 5 min {:.1}%", s.gap_p50, s.gap_p90, s.gap_p99, 100.0 * s.idle_share_5m);
    println!("cache hit ratio {:.1}%, rebuild requests {}, prefix changes {}, effort changes {}", 100.0 * s.cache_hit_ratio, s.rebuild_requests, s.prefix_changes, s.effort_changes);
    println!("recall (repeat call) rate {:.1}%, tool error rate {:.1}%", 100.0 * s.recall_rate, 100.0 * s.error_rate);
    println!("ttfb: known on {} requests, p50 {}ms, p95 {}ms; connect paid on {}, p50 {}ms, p95 {}ms",
        s.ttfb_known, s.ttfb_p50_ms, s.ttfb_p95_ms, s.connect_paid, s.connect_p50_ms, s.connect_p95_ms);
    println!("\n| tool | calls | p50 ms | p95 ms |\n|---|---|---|---|");
    for (n, c) in &s.tool_mix {
        println!("| {n} | {c} | {} | {} |", s.tool_latency_p50_ms[n], s.tool_latency_p95_ms[n]);
    }
}
