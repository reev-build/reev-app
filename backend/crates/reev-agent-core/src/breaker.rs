//! Circuit breaker ladder: a pure per-agent policy. Feed it what happened (`Ev`), call `beat(now)` on a timer or at
//! step boundaries, act on the `Decision`. One level per beat: healthy -> steer -> constrain -> stop, and back down
//! one level per healthy beat once a trip is older than `hold_ms`. Hard stop is OFF unless `allow_stop`.
//!
//! Trips: identical consecutive tool calls, consecutive API errors with no distinct call between, output-token
//! velocity above a cap, no progress while tokens burn, per-agent token / cost caps (cache reads excluded by the
//! caller's `billable` figure). False-positive guards: only NEW identical calls count (a trip resets its counter), a
//! level is held while the last trip is younger than `hold_ms`, the same steer is not resent within `resteer_ms`,
//! velocity is exempt during compaction and `compaction_grace_ms` after it, and a live user prompt is progress.
//! No clock, no I/O: time is always passed in, so every rule is unit-testable.
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Healthy,
    Steer,
    Constrain,
    Stop,
}

#[derive(Clone, Debug)]
pub struct BreakerCfg {
    pub identical_calls: usize,
    pub api_errors: usize,
    /// output tokens per minute; None = velocity check off
    pub max_out_tokens_per_min: Option<f64>,
    pub no_progress_ms: u64,
    pub no_progress_beats: u32,
    /// billable tokens (input + output + cache creation, NOT cache reads) for this agent
    pub token_cap: Option<u64>,
    pub cost_cap: Option<f64>,
    pub hold_ms: u64,
    pub resteer_ms: u64,
    pub compaction_grace_ms: u64,
    pub allow_stop: bool,
    /// floor-wide caps: summed over every session that has a breaker (same units as the per-agent caps)
    pub floor_token_cap: Option<u64>,
    pub floor_cost_cap: Option<f64>,
}
impl Default for BreakerCfg {
    fn default() -> Self {
        Self { identical_calls: 8, api_errors: 5, max_out_tokens_per_min: None, no_progress_ms: 300_000, no_progress_beats: 2, token_cap: None, cost_cap: None, hold_ms: 300_000, resteer_ms: 600_000, compaction_grace_ms: 90_000, allow_stop: false, floor_token_cap: None, floor_cost_cap: None }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trip {
    IdenticalCalls,
    ApiErrors,
    Velocity,
    NoProgress,
    TokenCap,
    CostCap,
    FloorCap,
}
impl Trip {
    pub fn name(&self) -> &'static str {
        match self {
            Trip::IdenticalCalls => "identicalCalls",
            Trip::ApiErrors => "apiErrors",
            Trip::Velocity => "velocity",
            Trip::NoProgress => "noProgress",
            Trip::TokenCap => "tokenCap",
            Trip::CostCap => "costCap",
            Trip::FloorCap => "floorCap",
        }
    }
    fn steer_text(&self) -> &'static str {
        match self {
            Trip::IdenticalCalls => "You repeated the same tool call many times in a row with the same input. Stop repeating it: change the approach, read the error, or ask the user.",
            Trip::ApiErrors => "Several model/API errors happened in a row with no new action in between. Pause, simplify the next step, and report the blocker if it persists.",
            Trip::Velocity => "Output is being produced much faster than expected. Slow down, be concise, and check the work is still on track.",
            Trip::NoProgress => "A lot of tokens were used with no new tool call, file change or user input for several minutes. State what is blocking you and pick one concrete next step.",
            Trip::TokenCap => "This agent reached its token budget. Wrap up: summarize state and what remains.",
            Trip::CostCap => "This agent reached its cost budget. Wrap up: summarize state and what remains.",
            Trip::FloorCap => "All agents together reached the shared token or cost budget. Wrap up: summarize state and what remains.",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Ev {
    /// a tool call was made; `key` from `call_key`
    ToolCall { key: String },
    ApiError,
    /// cumulative counters for this agent (output tokens, billable tokens without cache reads, cost)
    Usage { out_tokens: u64, billable: u64, cost: f64 },
    FileChange,
    UserPrompt,
    CompactionStart,
    CompactionEnd,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Decision {
    pub level: Level,
    /// level differs from the previous beat
    pub changed: bool,
    pub trips: Vec<Trip>,
    /// message for the agent's inbox, present only when it should be sent now
    pub steer: Option<String>,
}

/// Stable in-process key for a call: tool name + 128-bit hash of the input with every string cut at 4096 chars
/// (a 200-char prefix would collide on big edits).
pub fn call_key(name: &str, input: &Value) -> String {
    fn cap(v: &Value) -> Value {
        match v {
            Value::String(s) if s.chars().count() > 4096 => Value::String(s.chars().take(4096).collect()),
            Value::Array(a) => Value::Array(a.iter().map(cap).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), cap(v))).collect()),
            o => o.clone(),
        }
    }
    let s = cap(input).to_string();
    let (mut a, mut b) = (0xcbf29ce484222325u64, 0x84222325cbf29ce4u64);
    for byte in s.bytes() {
        a = (a ^ byte as u64).wrapping_mul(0x100000001b3);
        b = (b.rotate_left(5) ^ byte as u64).wrapping_mul(0x9e3779b97f4a7c15);
    }
    format!("{name}:{a:016x}{b:016x}:{}", s.len())
}

#[derive(Debug)]
pub struct Breaker {
    cfg: BreakerCfg,
    forced: Option<Trip>,
    level: Level,
    last_key: Option<String>,
    run: usize,
    err_streak: usize,
    // progress
    last_progress_ms: u64,
    burning: bool,
    stalled_beats: u32,
    // usage
    out_prev: u64,
    out_prev_ms: Option<u64>,
    out_now: u64,
    billable: u64,
    cost: f64,
    last_beat_ms: Option<u64>,
    // compaction
    compacting: bool,
    compact_end_ms: Option<u64>,
    // ladder memory
    last_trip_ms: Option<u64>,
    last_steer: Option<(Trip, u64)>,
}

impl Breaker {
    pub fn new(cfg: BreakerCfg, now_ms: u64) -> Self {
        Self { cfg, forced: None, level: Level::Healthy, last_key: None, run: 0, err_streak: 0, last_progress_ms: now_ms, burning: false, stalled_beats: 0, out_prev: 0, out_prev_ms: None, out_now: 0, billable: 0, cost: 0.0, last_beat_ms: None, compacting: false, compact_end_ms: None, last_trip_ms: None, last_steer: None }
    }

    pub fn level(&self) -> Level {
        self.level
    }

    /// The orchestrator / user signed off: back to healthy, counters cleared.
    pub fn reset(&mut self, now_ms: u64) {
        self.level = Level::Healthy;
        self.run = 0;
        self.err_streak = 0;
        self.stalled_beats = 0;
        self.last_trip_ms = None;
        self.last_progress_ms = now_ms;
    }

    pub fn observe(&mut self, ev: Ev, now_ms: u64) {
        match ev {
            Ev::ToolCall { key } => {
                if self.last_key.as_deref() == Some(key.as_str()) {
                    self.run += 1;
                } else {
                    self.run = 1;
                    self.last_key = Some(key);
                    self.err_streak = 0; // a distinct call
                    self.last_progress_ms = now_ms;
                    self.stalled_beats = 0;
                }
            }
            Ev::ApiError => self.err_streak += 1,
            Ev::Usage { out_tokens, billable, cost } => {
                if out_tokens > self.out_now {
                    self.burning = true;
                }
                if self.out_prev_ms.is_none() {
                    self.out_prev = self.out_now; // first sample: baseline
                    self.out_prev_ms = Some(now_ms);
                }
                self.out_now = out_tokens;
                self.billable = billable;
                self.cost = cost;
            }
            Ev::FileChange => {
                self.last_progress_ms = now_ms;
                self.stalled_beats = 0;
            }
            Ev::UserPrompt => {
                self.last_progress_ms = now_ms;
                self.stalled_beats = 0;
                self.run = 0;
                self.err_streak = 0;
                self.last_key = None;
            }
            Ev::CompactionStart => self.compacting = true,
            Ev::CompactionEnd => {
                self.compacting = false;
                self.compact_end_ms = Some(now_ms);
                // the compaction call itself burns tokens: do not count it
                self.out_prev = self.out_now;
                self.out_prev_ms = Some(now_ms);
                self.burning = false;
            }
        }
    }

    fn velocity_exempt(&self, now_ms: u64) -> bool {
        self.compacting || self.compact_end_ms.map_or(false, |e| now_ms.saturating_sub(e) < self.cfg.compaction_grace_ms)
    }

    /// (billable tokens, cost) seen so far, for floor-wide sums.
    pub fn spent(&self) -> (u64, f64) {
        (self.billable, self.cost)
    }

    /// Queue a trip decided outside this agent (floor-wide cap); the next beat counts it.
    pub fn force_trip(&mut self, t: Trip) {
        self.forced = Some(t);
    }

    pub fn beat(&mut self, now_ms: u64) -> Decision {
        let mut trips = vec![];
        if let Some(t) = self.forced.take() {
            trips.push(t);
        }
        if self.run >= self.cfg.identical_calls {
            trips.push(Trip::IdenticalCalls);
            self.run = 0; // judge only NEW identical calls afterwards
            self.last_key = None;
        }
        if self.err_streak >= self.cfg.api_errors {
            trips.push(Trip::ApiErrors);
            self.err_streak = 0;
        }
        if let (Some(cap), Some(prev_ms)) = (self.cfg.max_out_tokens_per_min, self.out_prev_ms) {
            if !self.velocity_exempt(now_ms) {
                let delta = self.out_now.saturating_sub(self.out_prev) as f64;
                // the larger of the sample gap and the beat gap: a late sample must not inflate the rate
                let gap = now_ms.saturating_sub(prev_ms).max(self.last_beat_ms.map_or(0, |b| now_ms.saturating_sub(b))).max(1);
                if delta / (gap as f64 / 60_000.0) > cap {
                    trips.push(Trip::Velocity);
                }
            }
        }
        if self.out_prev_ms.is_some() {
            self.out_prev = self.out_now;
            self.out_prev_ms = Some(now_ms);
        }
        if self.burning && now_ms.saturating_sub(self.last_progress_ms) >= self.cfg.no_progress_ms {
            self.stalled_beats += 1;
            if self.stalled_beats >= self.cfg.no_progress_beats {
                trips.push(Trip::NoProgress);
                self.stalled_beats = 0;
            }
        } else if !self.burning {
            self.stalled_beats = 0;
        }
        self.burning = false;
        if self.cfg.token_cap.map_or(false, |c| self.billable >= c) {
            trips.push(Trip::TokenCap);
        }
        if self.cfg.cost_cap.map_or(false, |c| self.cost >= c) {
            trips.push(Trip::CostCap);
        }
        self.last_beat_ms = Some(now_ms);

        let prev = self.level;
        let max = if self.cfg.allow_stop { Level::Stop } else { Level::Constrain };
        if !trips.is_empty() {
            self.last_trip_ms = Some(now_ms);
            self.level = match self.level {
                Level::Healthy => Level::Steer,
                Level::Steer => Level::Constrain,
                Level::Constrain | Level::Stop => Level::Stop,
            }
            .min(max);
        } else if self.level != Level::Healthy && self.last_trip_ms.map_or(true, |t| now_ms.saturating_sub(t) >= self.cfg.hold_ms) {
            self.level = match self.level {
                Level::Stop => Level::Constrain,
                Level::Constrain => Level::Steer,
                _ => Level::Healthy,
            };
        }
        let mut steer = None;
        if let Some(t) = trips.first() {
            let fresh = self.last_steer.as_ref().map_or(true, |(lt, at)| lt != t || now_ms.saturating_sub(*at) >= self.cfg.resteer_ms);
            if fresh {
                steer = Some(format!("[circuit breaker: {}] {}", t.name(), t.steer_text()));
                self.last_steer = Some((t.clone(), now_ms));
            }
        }
        Decision { level: self.level, changed: self.level != prev, trips, steer }
    }
}

/// Floor-wide caps over all agents' billable tokens and cost (cache reads excluded by the caller).
pub fn floor_exceeded(tokens: u64, cost: f64, token_cap: Option<u64>, cost_cap: Option<f64>) -> Option<Trip> {
    if token_cap.map_or(false, |c| tokens >= c) {
        Some(Trip::TokenCap)
    } else if cost_cap.map_or(false, |c| cost >= c) {
        Some(Trip::CostCap)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const MIN: u64 = 60_000;

    fn call(b: &mut Breaker, k: &str, t: u64) {
        b.observe(Ev::ToolCall { key: k.into() }, t);
    }

    #[test]
    fn key_does_not_collide_on_long_prefix_and_caps_strings() {
        let a = json!({"c": format!("{}A", "x".repeat(300))});
        let b = json!({"c": format!("{}B", "x".repeat(300))});
        assert_ne!(call_key("Edit", &a), call_key("Edit", &b), "200-char prefix would collide");
        let c = json!({"c": format!("{}A", "x".repeat(5000))});
        let d = json!({"c": format!("{}B", "x".repeat(5000))});
        assert_eq!(call_key("Edit", &c), call_key("Edit", &d), "strings are cut at 4096");
        assert_ne!(call_key("Edit", &a), call_key("Write", &a));
    }

    #[test]
    fn identical_calls_climb_one_level_per_beat_and_only_new_calls_count() {
        let mut b = Breaker::new(BreakerCfg::default(), 0);
        for _ in 0..8 {
            call(&mut b, "k", 1000);
        }
        let d = b.beat(2000);
        assert_eq!((d.level, d.trips.clone()), (Level::Steer, vec![Trip::IdenticalCalls]));
        assert!(d.steer.is_some());
        // the same 8 are not judged again
        let d = b.beat(3000);
        assert!(d.trips.is_empty() && d.level == Level::Steer, "held");
        for _ in 0..8 {
            call(&mut b, "k", 4000);
        }
        let d = b.beat(5000);
        assert_eq!(d.level, Level::Constrain);
        assert!(d.steer.is_none(), "same steer is not resent inside 10 minutes");
        for _ in 0..8 {
            call(&mut b, "k", 6000);
        }
        assert_eq!(b.beat(7000).level, Level::Constrain, "hard stop is off by default");
    }

    #[test]
    fn stop_only_when_allowed() {
        let mut b = Breaker::new(BreakerCfg { allow_stop: true, ..Default::default() }, 0);
        let mut t = 0;
        let mut last = Level::Healthy;
        for _ in 0..3 {
            for _ in 0..8 {
                call(&mut b, "k", t);
            }
            t += 1000;
            last = b.beat(t).level;
        }
        assert_eq!(last, Level::Stop);
    }

    #[test]
    fn de_escalates_one_level_per_healthy_beat_after_hold() {
        let mut b = Breaker::new(BreakerCfg::default(), 0);
        for _ in 0..8 {
            call(&mut b, "k", 0);
        }
        b.beat(1000);
        for _ in 0..8 {
            call(&mut b, "k", 2000);
        }
        assert_eq!(b.beat(3000).level, Level::Constrain);
        assert_eq!(b.beat(3000 + 4 * MIN).level, Level::Constrain, "held while the trip is under 5 minutes old");
        let d = b.beat(3000 + 5 * MIN);
        assert_eq!((d.level, d.changed), (Level::Steer, true));
        assert_eq!(b.beat(3000 + 5 * MIN + 1000).level, Level::Healthy);
    }

    #[test]
    fn api_errors_need_no_distinct_call_between() {
        let mut b = Breaker::new(BreakerCfg::default(), 0);
        for _ in 0..4 {
            b.observe(Ev::ApiError, 10);
        }
        call(&mut b, "a", 20);
        b.observe(Ev::ApiError, 30);
        assert!(b.beat(40).trips.is_empty(), "a distinct call reset the streak");
        for _ in 0..5 {
            b.observe(Ev::ApiError, 50);
        }
        assert_eq!(b.beat(60).trips, vec![Trip::ApiErrors]);
    }

    #[test]
    fn velocity_uses_the_larger_gap_and_is_exempt_around_compaction() {
        let cfg = BreakerCfg { max_out_tokens_per_min: Some(1000.0), ..Default::default() };
        let mut b = Breaker::new(cfg, 0);
        b.observe(Ev::Usage { out_tokens: 0, billable: 0, cost: 0.0 }, 0);
        b.beat(0);
        b.observe(Ev::Usage { out_tokens: 5000, billable: 5000, cost: 0.0 }, MIN);
        assert_eq!(b.beat(MIN).trips, vec![Trip::Velocity], "5000 tokens in a minute");
        // same burst but the beat gap is 10 minutes: 500/min, fine
        let mut b = Breaker::new(BreakerCfg { max_out_tokens_per_min: Some(1000.0), ..Default::default() }, 0);
        b.observe(Ev::Usage { out_tokens: 0, billable: 0, cost: 0.0 }, 0);
        b.beat(0);
        b.observe(Ev::Usage { out_tokens: 5000, billable: 5000, cost: 0.0 }, 10 * MIN);
        assert!(b.beat(10 * MIN).trips.is_empty());
        // compaction + grace
        let mut b = Breaker::new(BreakerCfg { max_out_tokens_per_min: Some(1000.0), ..Default::default() }, 0);
        b.observe(Ev::Usage { out_tokens: 0, billable: 0, cost: 0.0 }, 0);
        b.beat(0);
        b.observe(Ev::CompactionStart, 1000);
        b.observe(Ev::Usage { out_tokens: 9000, billable: 9000, cost: 0.0 }, 20_000);
        assert!(b.beat(30_000).trips.is_empty(), "during compaction");
        b.observe(Ev::CompactionEnd, 31_000);
        b.observe(Ev::Usage { out_tokens: 19_000, billable: 19_000, cost: 0.0 }, 60_000);
        assert!(b.beat(60_000).trips.is_empty(), "inside the 90 s grace");
    }

    #[test]
    fn no_progress_needs_burning_tokens_two_beats_and_a_user_prompt_resets() {
        let mut b = Breaker::new(BreakerCfg::default(), 0);
        let mut out = 0;
        let mut burn = |b: &mut Breaker, t: u64| {
            out += 100;
            b.observe(Ev::Usage { out_tokens: out, billable: out, cost: 0.0 }, t);
        };
        burn(&mut b, 6 * MIN);
        assert!(b.beat(6 * MIN).trips.is_empty(), "first stalled beat");
        burn(&mut b, 7 * MIN);
        assert_eq!(b.beat(7 * MIN).trips, vec![Trip::NoProgress]);
        // idle (not burning) is not a trip
        let mut b = Breaker::new(BreakerCfg::default(), 0);
        assert!(b.beat(10 * MIN).trips.is_empty() && b.beat(11 * MIN).trips.is_empty());
        // a live user prompt is progress
        let mut b = Breaker::new(BreakerCfg::default(), 0);
        b.observe(Ev::Usage { out_tokens: 100, billable: 100, cost: 0.0 }, 6 * MIN);
        b.observe(Ev::UserPrompt, 6 * MIN);
        assert!(b.beat(6 * MIN).trips.is_empty());
        b.observe(Ev::Usage { out_tokens: 200, billable: 200, cost: 0.0 }, 7 * MIN);
        assert!(b.beat(7 * MIN).trips.is_empty());
    }

    #[test]
    fn caps_and_floor_and_signoff() {
        let mut b = Breaker::new(BreakerCfg { token_cap: Some(1000), cost_cap: Some(1.0), ..Default::default() }, 0);
        b.observe(Ev::Usage { out_tokens: 10, billable: 1200, cost: 0.5 }, 10);
        assert_eq!(b.beat(20).trips, vec![Trip::TokenCap]);
        b.observe(Ev::Usage { out_tokens: 10, billable: 100, cost: 2.0 }, 30);
        assert!(b.beat(40).trips.contains(&Trip::CostCap));
        b.reset(50);
        assert_eq!(b.level(), Level::Healthy);
        assert_eq!(floor_exceeded(10, 0.1, Some(5), None), Some(Trip::TokenCap));
        assert_eq!(floor_exceeded(1, 9.0, Some(5), Some(5.0)), Some(Trip::CostCap));
        assert_eq!(floor_exceeded(1, 1.0, None, None), None);
    }
}
