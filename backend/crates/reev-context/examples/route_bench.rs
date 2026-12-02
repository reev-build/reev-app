use reev_context::router::*;
fn main() {
    let n = 500u64;
    println!("| scenario | policy | solve rate | mean cost | cost per solved | mean turns | strong-turn share | escalations |");
    println!("|---|---|---|---|---|---|---|---|");
    let scenarios: Vec<(&str, SimCfg)> = vec![
        ("hard 30%, strong 12x", SimCfg::default()),
        ("hard 10%", SimCfg { hard_frac: 0.1, ..Default::default() }),
        ("hard 60%", SimCfg { hard_frac: 0.6, ..Default::default() }),
        ("strong 4x", SimCfg { cost_strong: 4.0, ..Default::default() }),
        ("strong 30x", SimCfg { cost_strong: 30.0, ..Default::default() }),
        ("switch cost 0", SimCfg { switch_cost: 0.0, ..Default::default() }),
        ("cheap weak on hard (p=.05), cap 40 turns", SimCfg { p_cheap: [0.9, 0.05], max_turns: 40, ..Default::default() }),
        ("cheap weak on hard (p=.05), cap 25 turns", SimCfg { p_cheap: [0.9, 0.05], max_turns: 25, ..Default::default() }),
        ("cheap weak, hard 60%, cap 40", SimCfg { p_cheap: [0.9, 0.05], hard_frac: 0.6, max_turns: 40, ..Default::default() }),
    ];
    for (name, cfg) in scenarios {
        let pols = vec![
            RoutePolicy::AlwaysCheap,
            RoutePolicy::AlwaysStrong,
            RoutePolicy::Random(0.3),
            RoutePolicy::Oracle,
            RoutePolicy::Stuck(StuckCfg { repeat_calls: 2, repeat_errors: 2, ..Default::default() }),
            RoutePolicy::Stuck(StuckCfg::default()),
            RoutePolicy::Stuck(StuckCfg { repeat_calls: 4, repeat_errors: 4, ..Default::default() }),
        ];
        for p in pols {
            let (mut solved, mut cost, mut turns, mut st, mut esc) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for s in 1..=n {
                let r = simulate(&cfg, &p, s);
                solved += r.solved as u32 as f64; cost += r.cost; turns += r.turns as f64; st += r.strong_turns as f64; esc += r.escalations as f64;
            }
            let nn = n as f64;
            println!("| {} | {} | {:.1}% | {:.1} | {:.1} | {:.1} | {:.0}% | {:.1} |", name, p.name(), 100.0 * solved / nn, cost / nn, if solved > 0.0 { cost / solved } else { f64::NAN }, turns / nn, 100.0 * st / turns, esc / nn);
        }
    }
}
