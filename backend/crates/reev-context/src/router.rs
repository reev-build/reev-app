//! Scout-then-route with verified escalation (SRVE).
//!
//! A cheap model drives the session by default. Harness-level, model-agnostic stuck signals decide when a turn
//! is escalated to a strong model: repeated identical tool calls, repeated identical errors, edit/revert
//! oscillation, and long error streaks. No learned router and no extra model call. The escalation is sticky for
//! `hold` turns (switching models costs a prefix-cache rewrite) and ends when the strong model makes progress.
use std::collections::VecDeque;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ok,
    /// Hash of the normalised error message.
    Err(u64),
}

/// One tool event as the harness sees it. No model internals needed.
#[derive(Clone, Debug)]
pub struct Ev {
    pub tool: u32,
    pub args_hash: u64,
    pub outcome: Outcome,
    /// For edits: (path hash, hash of file content after the edit).
    pub edit: Option<(u64, u64)>,
}

#[derive(Clone, Debug)]
pub struct StuckCfg {
    pub window: usize,
    /// Same (tool,args) this many times in the window.
    pub repeat_calls: usize,
    /// Same error hash this many times in the window.
    pub repeat_errors: usize,
    /// Consecutive failing events.
    pub error_streak: usize,
    /// Escalate when the score reaches this.
    pub score_at: u32,
    /// Turns to stay on the strong model after escalating (at least).
    pub hold: usize,
}
impl Default for StuckCfg {
    fn default() -> Self {
        StuckCfg { window: 8, repeat_calls: 3, repeat_errors: 3, error_streak: 4, score_at: 2, hold: 3 }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Signals {
    pub repeat_call: bool,
    pub repeat_error: bool,
    pub oscillation: bool,
    pub streak: bool,
}
impl Signals {
    pub fn score(&self) -> u32 {
        2 * (self.repeat_call as u32 + self.repeat_error as u32 + self.oscillation as u32) + self.streak as u32
    }
    pub fn reasons(&self) -> Vec<&'static str> {
        let mut v = vec![];
        if self.repeat_call { v.push("repeat-call") }
        if self.repeat_error { v.push("repeat-error") }
        if self.oscillation { v.push("edit-oscillation") }
        if self.streak { v.push("error-streak") }
        v
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Cheap,
    Strong,
}

pub struct Router {
    pub cfg: StuckCfg,
    win: VecDeque<Ev>,
    tier: Tier,
    hold_left: usize,
    pub escalations: usize,
    pub switches: usize,
}

impl Router {
    pub fn new(cfg: StuckCfg) -> Self {
        Router { cfg, win: VecDeque::new(), tier: Tier::Cheap, hold_left: 0, escalations: 0, switches: 0 }
    }
    pub fn tier(&self) -> Tier {
        self.tier
    }
    pub fn signals(&self) -> Signals {
        let c = &self.cfg;
        let w = &self.win;
        let mut s = Signals::default();
        for e in w.iter() {
            let n = w.iter().filter(|x| x.tool == e.tool && x.args_hash == e.args_hash).count();
            if n >= c.repeat_calls { s.repeat_call = true }
            if let Outcome::Err(h) = e.outcome {
                if w.iter().filter(|x| x.outcome == Outcome::Err(h)).count() >= c.repeat_errors { s.repeat_error = true }
            }
        }
        // oscillation: content for a path returns to an earlier value after a different one
        let edits: Vec<(u64, u64)> = w.iter().filter_map(|e| e.edit).collect();
        for i in 0..edits.len() {
            for j in i + 2..edits.len() {
                if edits[i] == edits[j] && edits[i + 1..j].iter().any(|x| x.0 == edits[i].0 && x.1 != edits[i].1) {
                    s.oscillation = true;
                }
            }
        }
        let tail_err = w.iter().rev().take_while(|e| matches!(e.outcome, Outcome::Err(_))).count();
        s.streak = tail_err >= c.error_streak;
        s
    }
    /// Feed the latest event; returns the tier for the NEXT model turn.
    pub fn observe(&mut self, ev: Ev) -> Tier {
        let was_ok = ev.outcome == Outcome::Ok;
        self.win.push_back(ev);
        while self.win.len() > self.cfg.window {
            self.win.pop_front();
        }
        let stuck = self.signals().score() >= self.cfg.score_at;
        match self.tier {
            Tier::Cheap => {
                if stuck {
                    self.tier = Tier::Strong;
                    self.hold_left = self.cfg.hold;
                    self.escalations += 1;
                    self.switches += 1;
                    self.win.clear(); // fresh evidence for the strong model
                }
            }
            Tier::Strong => {
                if self.hold_left > 0 {
                    self.hold_left -= 1;
                }
                if self.hold_left == 0 && was_ok {
                    self.tier = Tier::Cheap;
                    self.switches += 1;
                }
            }
        }
        self.tier
    }
}

// ---------------- simulation ----------------

/// Two-model capability sim. A task has `steps` sub-steps; each is easy or hard. A model solves a step per
/// attempt with probability `p[model][hard]`. A failed attempt emits an error event, often a repeat of the
/// previous call (models retry the same thing), which is what the detector sees.
#[derive(Clone, Debug)]
pub struct SimCfg {
    pub steps: usize,
    pub hard_frac: f64,
    pub p_cheap: [f64; 2],
    pub p_strong: [f64; 2],
    pub cost_cheap: f64,
    pub cost_strong: f64,
    /// Cache rewrite charge when switching model (in cheap-turn units, scales with how long the task ran).
    pub switch_cost: f64,
    pub max_turns: usize,
    /// Probability a failed attempt repeats the identical call.
    pub p_repeat: f64,
}
impl Default for SimCfg {
    fn default() -> Self {
        SimCfg { steps: 10, hard_frac: 0.3, p_cheap: [0.9, 0.2], p_strong: [0.95, 0.75], cost_cheap: 1.0, cost_strong: 12.0, switch_cost: 3.0, max_turns: 120, p_repeat: 0.6 }
    }
}

#[derive(Clone, Debug)]
pub enum RoutePolicy {
    AlwaysCheap,
    AlwaysStrong,
    /// Strong with probability q per turn.
    Random(f64),
    /// Strong exactly on hard steps (unattainable upper bound).
    Oracle,
    Stuck(StuckCfg),
}
impl RoutePolicy {
    pub fn name(&self) -> String {
        match self {
            RoutePolicy::AlwaysCheap => "always-cheap".into(),
            RoutePolicy::AlwaysStrong => "always-strong".into(),
            RoutePolicy::Random(q) => format!("random-{q}"),
            RoutePolicy::Oracle => "oracle".into(),
            RoutePolicy::Stuck(c) => format!("stuck(rep={},hold={})", c.repeat_calls, c.hold),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SimResult {
    pub solved: bool,
    pub turns: usize,
    pub cost: f64,
    pub strong_turns: usize,
    pub escalations: usize,
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

pub fn simulate(cfg: &SimCfg, policy: &RoutePolicy, seed: u64) -> SimResult {
    let mut rng = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
    let hard: Vec<bool> = (0..cfg.steps).map(|_| rng.f() < cfg.hard_frac).collect();
    let mut router = match policy {
        RoutePolicy::Stuck(c) => Some(Router::new(c.clone())),
        _ => None,
    };
    let mut r = SimResult::default();
    let mut step = 0;
    let mut attempt = 0u64;
    let mut last_args = 0u64;
    let mut prev_strong = false;
    let mut next_tier = Tier::Cheap;
    while step < cfg.steps && r.turns < cfg.max_turns {
        let strong = match policy {
            RoutePolicy::AlwaysCheap => false,
            RoutePolicy::AlwaysStrong => true,
            RoutePolicy::Random(q) => rng.f() < *q,
            RoutePolicy::Oracle => hard[step],
            RoutePolicy::Stuck(_) => next_tier == Tier::Strong,
        };
        if strong != prev_strong && r.turns > 0 {
            // switching model invalidates the prefix cache; grows with progress made
            r.cost += cfg.switch_cost * (1.0 + step as f64 / 4.0);
        }
        prev_strong = strong;
        r.turns += 1;
        r.cost += if strong { cfg.cost_strong } else { cfg.cost_cheap };
        if strong {
            r.strong_turns += 1;
        }
        let p = if strong { cfg.p_strong[hard[step] as usize] } else { cfg.p_cheap[hard[step] as usize] };
        let ok = rng.f() < p;
        let ev = if ok {
            attempt = 0;
            last_args = rng.next();
            step += 1;
            Ev { tool: 1, args_hash: last_args, outcome: Outcome::Ok, edit: None }
        } else {
            attempt += 1;
            if !(attempt > 1 && rng.f() < cfg.p_repeat) {
                last_args = rng.next();
            }
            let err = if rng.f() < cfg.p_repeat { 1000 + step as u64 } else { rng.next() };
            Ev { tool: 2, args_hash: last_args, outcome: Outcome::Err(err), edit: None }
        };
        if let Some(rt) = router.as_mut() {
            next_tier = rt.observe(ev);
        }
    }
    r.solved = step >= cfg.steps;
    r.escalations = router.map_or(0, |x| x.escalations);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn err(tool: u32, args: u64, e: u64) -> Ev {
        Ev { tool, args_hash: args, outcome: Outcome::Err(e), edit: None }
    }
    fn ok(tool: u32, args: u64) -> Ev {
        Ev { tool, args_hash: args, outcome: Outcome::Ok, edit: None }
    }

    #[test]
    fn single_failure_does_not_escalate() {
        let mut r = Router::new(StuckCfg::default());
        r.observe(ok(1, 1));
        assert_eq!(r.observe(err(2, 5, 9)), Tier::Cheap);
        assert_eq!(r.observe(ok(2, 6)), Tier::Cheap);
    }

    #[test]
    fn repeated_call_escalates_then_returns() {
        let mut r = Router::new(StuckCfg { hold: 2, ..Default::default() });
        r.observe(err(2, 5, 9));
        r.observe(err(2, 5, 8));
        assert_eq!(r.observe(err(2, 5, 7)), Tier::Strong);
        assert_eq!(r.escalations, 1);
        // hold: stays strong for 2 turns even on success of first
        assert_eq!(r.observe(ok(2, 6)), Tier::Strong);
        assert_eq!(r.observe(ok(2, 7)), Tier::Cheap);
    }

    #[test]
    fn repeated_error_escalates() {
        let mut r = Router::new(StuckCfg::default());
        r.observe(err(2, 1, 42));
        r.observe(err(3, 2, 42));
        assert_eq!(r.observe(err(4, 3, 42)), Tier::Strong);
    }

    #[test]
    fn edit_oscillation_detected() {
        let mut r = Router::new(StuckCfg::default());
        let e = |h| Ev { tool: 7, args_hash: h, outcome: Outcome::Ok, edit: Some((1, h)) };
        r.observe(e(10));
        r.observe(e(20));
        assert!(!r.signals().oscillation);
        assert_eq!(r.observe(e(10)), Tier::Strong);
    }

    #[test]
    fn error_streak_alone_is_weak() {
        let mut r = Router::new(StuckCfg::default());
        for i in 0..3 {
            assert_eq!(r.observe(err(2, i, 100 + i)), Tier::Cheap);
        }
        // fourth distinct error: streak scores 1 (< 2), still cheap
        assert_eq!(r.observe(err(2, 9, 999)), Tier::Cheap);
    }

    #[test]
    fn simulation_deterministic_and_sane() {
        let c = SimCfg::default();
        let a = simulate(&c, &RoutePolicy::Stuck(StuckCfg::default()), 3);
        let b = simulate(&c, &RoutePolicy::Stuck(StuckCfg::default()), 3);
        assert_eq!((a.cost, a.turns), (b.cost, b.turns));
        let strong = simulate(&c, &RoutePolicy::AlwaysStrong, 3);
        assert!(strong.strong_turns == strong.turns);
    }

    #[test]
    fn stuck_cheaper_than_strong_on_average() {
        let c = SimCfg::default();
        let n = 200u64;
        let avg = |p: &RoutePolicy| (1..=n).map(|s| simulate(&c, p, s).cost).sum::<f64>() / n as f64;
        let st = avg(&RoutePolicy::Stuck(StuckCfg::default()));
        let sg = avg(&RoutePolicy::AlwaysStrong);
        assert!(st < sg, "{st} !< {sg}");
    }
}
