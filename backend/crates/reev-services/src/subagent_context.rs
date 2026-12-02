//! Subagent context-management policy (REEV feature, Ahmed 2026-12-02).
//!
//! Pure decision logic, no I/O. The SubagentRunsPort (engine overlay60) feeds each run's token usage
//! in and executes the returned [`Decision`]; the hub `host/subagent-runs/policySet` command stores a
//! [`Policy`]; the Subagents page renders [`RunContextView`].
//!
//! Defaults: `thresholdPct` 40, `action` compact (handoff is opt-in), `backstopPct` 80.
//! At the threshold the configured action fires. At the backstop the run is always compacted, even
//! when the action is handoff, because a handoff needs headroom to write its brief. A handoff that
//! is not allowed (5 handoffs used; a successor runs at the same depth, so depth never blocks it) degrades to compact instead of failing.
use serde_json::{json, Value};

pub const DEFAULT_THRESHOLD_PCT: u8 = 40;
pub const DEFAULT_BACKSTOP_PCT: u8 = 80;
/// Engine overlay60 limit on handoffs per run chain.
pub const MAX_HANDOFFS: u32 = 5;
/// Engine overlay60 cap on a handoff brief, in chars (`MAX_BRIEF_CHARS`).
pub const HANDOFF_BRIEF_CAP: usize = 20_000;
pub const MIN_THRESHOLD_PCT: u8 = 10;
pub const MAX_BACKSTOP_PCT: u8 = 95;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Compact,
    Handoff,
}

impl Action {
    pub fn as_str(self) -> &'static str {
        match self {
            Action::Compact => "compact",
            Action::Handoff => "handoff",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub threshold_pct: u8,
    pub action: Action,
    pub backstop_pct: u8,
}

impl Default for Policy {
    fn default() -> Self {
        Policy { threshold_pct: DEFAULT_THRESHOLD_PCT, action: Action::Compact, backstop_pct: DEFAULT_BACKSTOP_PCT }
    }
}

impl Policy {
    /// Strict parse for `policySet`: unknown action, non-integer or out-of-range values are errors.
    /// Missing fields keep their defaults. `threshold < backstop` is required.
    pub fn from_value(v: &Value) -> Result<Policy, String> {
        let o = v.as_object().ok_or("policy must be an object")?;
        let mut p = Policy::default();
        if let Some(t) = o.get("thresholdPct") {
            p.threshold_pct = pct(t, "thresholdPct")?;
        }
        if let Some(b) = o.get("backstopPct") {
            p.backstop_pct = pct(b, "backstopPct")?;
        }
        if let Some(a) = o.get("action") {
            p.action = match a.as_str() {
                Some("compact") => Action::Compact,
                Some("handoff") => Action::Handoff,
                _ => return Err("action must be \"compact\" or \"handoff\"".into()),
            };
        }
        p.validate()?;
        Ok(p)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.threshold_pct < MIN_THRESHOLD_PCT {
            return Err(format!("thresholdPct must be >= {MIN_THRESHOLD_PCT}"));
        }
        if self.backstop_pct > MAX_BACKSTOP_PCT {
            return Err(format!("backstopPct must be <= {MAX_BACKSTOP_PCT}"));
        }
        if self.threshold_pct >= self.backstop_pct {
            return Err("thresholdPct must be below backstopPct".into());
        }
        Ok(())
    }

    pub fn to_value(&self) -> Value {
        json!({"thresholdPct": self.threshold_pct, "action": self.action.as_str(), "backstopPct": self.backstop_pct})
    }
}

fn pct(v: &Value, name: &str) -> Result<u8, String> {
    let n = v.as_u64().ok_or_else(|| format!("{name} must be a whole number"))?;
    if n > 100 {
        return Err(format!("{name} must be 0-100"));
    }
    Ok(n as u8)
}

/// Per-run facts the port knows.
#[derive(Clone, Copy, Debug, Default)]
pub struct RunContext {
    pub used_tokens: u64,
    /// 0 = unknown window; no automatic action is taken.
    pub max_tokens: u64,
    /// Handoffs already performed in this run chain.
    pub handoffs_done: u32,
    /// A compact or handoff is already in flight for this run; never stack a second one.
    pub action_pending: bool,
    /// The run is finished or stopped.
    pub terminal: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    None,
    Compact(Why),
    Handoff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Threshold,
    /// Over the backstop: compaction regardless of the configured action.
    Backstop,
    /// Handoff configured but not allowed (handoff limit reached), so compacting instead.
    HandoffUnavailable,
}

/// Used percent of the window, floor, 0 when the window is unknown. Saturates at 100.
pub fn used_pct(used: u64, max: u64) -> u8 {
    if max == 0 {
        return 0;
    }
    ((used.min(max) as u128 * 100) / max as u128) as u8
}

pub fn handoff_allowed(c: &RunContext) -> bool {
    c.handoffs_done < MAX_HANDOFFS
}

pub fn decide(p: &Policy, c: &RunContext) -> Decision {
    if c.terminal || c.action_pending || c.max_tokens == 0 {
        return Decision::None;
    }
    let pc = used_pct(c.used_tokens, c.max_tokens);
    if pc >= p.backstop_pct {
        return Decision::Compact(Why::Backstop);
    }
    if pc < p.threshold_pct {
        return Decision::None;
    }
    match p.action {
        Action::Compact => Decision::Compact(Why::Threshold),
        Action::Handoff if handoff_allowed(c) => Decision::Handoff,
        Action::Handoff => Decision::Compact(Why::HandoffUnavailable),
    }
}

/// Page state for one run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Ok,
    /// At or over the threshold.
    Warn,
    /// At or over the backstop.
    Critical,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Ok => "ok",
            Level::Warn => "warn",
            Level::Critical => "critical",
        }
    }
}

pub fn level(p: &Policy, used: u64, max: u64) -> Level {
    let pc = used_pct(used, max);
    if max == 0 {
        Level::Ok
    } else if pc >= p.backstop_pct {
        Level::Critical
    } else if pc >= p.threshold_pct {
        Level::Warn
    } else {
        Level::Ok
    }
}

/// Wire view for the Subagents page: `{usedTokens, maxTokens, usedPct, level, handoffsLeft,
/// canHandoff, next}` where `next` is what the policy would do right now.
pub fn run_context_view(p: &Policy, c: &RunContext) -> Value {
    let next = match decide(p, c) {
        Decision::None => "none",
        Decision::Compact(_) => "compact",
        Decision::Handoff => "handoff",
    };
    json!({
        "usedTokens": c.used_tokens,
        "maxTokens": c.max_tokens,
        "usedPct": used_pct(c.used_tokens, c.max_tokens),
        "level": level(p, c.used_tokens, c.max_tokens).as_str(),
        "handoffsLeft": MAX_HANDOFFS.saturating_sub(c.handoffs_done),
        "canHandoff": !c.terminal && handoff_allowed(c),
        "next": next,
    })
}

/// Cap a handoff brief to [`HANDOFF_BRIEF_CAP`] chars (same rule as the engine). The brief is
/// model-written text and stays untrusted data for the successor; overlay60 marks it.
pub fn cap_brief(s: &str) -> String {
    s.chars().take(HANDOFF_BRIEF_CAP).collect()
}

/// `SubagentRunsPort::report` answer for the policy store: takes the engine's report payload
/// (`tokensUsed`, `contextWindow`, optional `runId`) plus the store's handoff count for the run chain
/// and returns `{directive, reason, contextPct}`. `stopRequested` is the user's Stop from the page
/// and always wins; `actionPending` suppresses a second compact/handoff while one is in flight.
pub fn report_directive(p: &Policy, payload: &Value, handoffs_done: u32, stop_requested: bool, action_pending: bool) -> Value {
    let used = payload["tokensUsed"].as_u64().unwrap_or(0);
    let max = payload["contextWindow"].as_u64().unwrap_or(0);
    let pc = used_pct(used, max);
    if stop_requested {
        return json!({"directive": "stop", "reason": "stopped by user", "contextPct": pc});
    }
    let c = RunContext { used_tokens: used, max_tokens: max, handoffs_done, action_pending, terminal: false };
    let (d, why) = match decide(p, &c) {
        Decision::None => ("none", String::new()),
        Decision::Handoff => ("handoff", format!("context {pc}% reached the {}% threshold (policy: handoff)", p.threshold_pct)),
        Decision::Compact(Why::Threshold) => ("compact", format!("context {pc}% reached the {}% threshold", p.threshold_pct)),
        Decision::Compact(Why::Backstop) => ("compact", format!("context {pc}% reached the {}% backstop", p.backstop_pct)),
        Decision::Compact(Why::HandoffUnavailable) => ("compact", format!("context {pc}% reached the {}% threshold; handoff limit reached, compacting instead", p.threshold_pct)),
    };
    json!({"directive": d, "reason": why, "contextPct": pc})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(used: u64) -> RunContext {
        RunContext { used_tokens: used, max_tokens: 1000, ..Default::default() }
    }

    #[test]
    fn defaults_are_40_compact_80() {
        let p = Policy::default();
        assert_eq!((p.threshold_pct, p.action, p.backstop_pct), (40, Action::Compact, 80));
        assert_eq!(p.to_value(), json!({"thresholdPct": 40, "action": "compact", "backstopPct": 80}));
    }

    #[test]
    fn below_threshold_does_nothing_at_threshold_compacts() {
        let p = Policy::default();
        assert_eq!(decide(&p, &ctx(399)), Decision::None);
        assert_eq!(decide(&p, &ctx(400)), Decision::Compact(Why::Threshold));
        assert_eq!(decide(&p, &ctx(799)), Decision::Compact(Why::Threshold));
        assert_eq!(decide(&p, &ctx(800)), Decision::Compact(Why::Backstop));
        assert_eq!(decide(&p, &ctx(5000)), Decision::Compact(Why::Backstop));
    }

    #[test]
    fn handoff_is_opt_in_and_backstop_still_compacts() {
        let p = Policy { action: Action::Handoff, ..Policy::default() };
        assert_eq!(decide(&p, &ctx(500)), Decision::Handoff);
        assert_eq!(decide(&p, &ctx(850)), Decision::Compact(Why::Backstop));
    }

    #[test]
    fn handoff_degrades_to_compact_at_limits() {
        let p = Policy { action: Action::Handoff, ..Policy::default() };
        let mut c = ctx(500);
        c.handoffs_done = MAX_HANDOFFS;
        assert_eq!(decide(&p, &c), Decision::Compact(Why::HandoffUnavailable));
        let mut c = ctx(500);
        c.handoffs_done = MAX_HANDOFFS - 1;
        assert_eq!(decide(&p, &c), Decision::Handoff);
    }

    #[test]
    fn never_acts_when_pending_terminal_or_window_unknown() {
        let p = Policy::default();
        let mut c = ctx(900);
        c.action_pending = true;
        assert_eq!(decide(&p, &c), Decision::None);
        let mut c = ctx(900);
        c.terminal = true;
        assert_eq!(decide(&p, &c), Decision::None);
        let c = RunContext { used_tokens: 900, max_tokens: 0, ..Default::default() };
        assert_eq!(decide(&p, &c), Decision::None);
        assert_eq!(used_pct(5, 0), 0);
    }

    #[test]
    fn used_pct_floors_and_saturates() {
        assert_eq!(used_pct(399, 1000), 39);
        assert_eq!(used_pct(2000, 1000), 100);
        assert_eq!(used_pct(u64::MAX, u64::MAX), 100);
    }

    #[test]
    fn parse_accepts_partial_and_rejects_bad_values() {
        let p = Policy::from_value(&json!({"action": "handoff"})).unwrap();
        assert_eq!((p.threshold_pct, p.action, p.backstop_pct), (40, Action::Handoff, 80));
        let p = Policy::from_value(&json!({"thresholdPct": 60, "backstopPct": 90})).unwrap();
        assert_eq!((p.threshold_pct, p.backstop_pct), (60, 90));
        for bad in [
            json!({"action": "stop"}),
            json!({"action": 1}),
            json!({"thresholdPct": 40.5}),
            json!({"thresholdPct": "40"}),
            json!({"thresholdPct": -1}),
            json!({"thresholdPct": 101}),
            json!({"thresholdPct": 5}),
            json!({"backstopPct": 99}),
            json!({"thresholdPct": 80}),
            json!({"thresholdPct": 70, "backstopPct": 60}),
            json!([]),
        ] {
            assert!(Policy::from_value(&bad).is_err(), "{bad}");
        }
        let p = Policy::from_value(&json!({})).unwrap();
        assert_eq!(p, Policy::default());
    }

    #[test]
    fn view_levels_and_next() {
        let p = Policy::default();
        let v = run_context_view(&p, &ctx(100));
        assert_eq!((v["level"].as_str(), v["next"].as_str(), v["usedPct"].as_u64()), (Some("ok"), Some("none"), Some(10)));
        let v = run_context_view(&p, &ctx(450));
        assert_eq!((v["level"].as_str(), v["next"].as_str()), (Some("warn"), Some("compact")));
        let v = run_context_view(&p, &ctx(900));
        assert_eq!(v["level"], "critical");
        let mut c = ctx(100);
        c.handoffs_done = 2;
        let v = run_context_view(&p, &c);
        assert_eq!((v["handoffsLeft"].as_u64(), v["canHandoff"].as_bool()), (Some(3), Some(true)));
        c.terminal = true;
        assert_eq!(run_context_view(&p, &c)["canHandoff"], false);
    }

    #[test]
    fn brief_cap_counts_chars_like_the_engine() {
        let s = "é".repeat(HANDOFF_BRIEF_CAP + 5);
        let c = cap_brief(&s);
        assert_eq!(c.chars().count(), HANDOFF_BRIEF_CAP);
        assert_eq!(cap_brief("short"), "short");
    }

    #[test]
    fn report_directive_matches_the_port_wire_shape() {
        let p = Policy::default();
        let r = |used: u64| report_directive(&p, &json!({"runId": "r1", "tokensUsed": used, "contextWindow": 1000}), 0, false, false);
        assert_eq!(r(100), json!({"directive": "none", "reason": "", "contextPct": 10}));
        let v = r(450);
        assert_eq!((v["directive"].as_str(), v["contextPct"].as_u64()), (Some("compact"), Some(45)));
        assert!(v["reason"].as_str().unwrap().contains("40% threshold"));
        assert!(r(900)["reason"].as_str().unwrap().contains("backstop"));
        let h = Policy { action: Action::Handoff, ..p };
        let pl = json!({"tokensUsed": 450, "contextWindow": 1000});
        assert_eq!(report_directive(&h, &pl, 0, false, false)["directive"], "handoff");
        let v = report_directive(&h, &pl, MAX_HANDOFFS, false, false);
        assert_eq!(v["directive"], "compact");
        assert!(v["reason"].as_str().unwrap().contains("handoff limit"));
        // stop always wins, pending suppresses, missing fields are inert
        assert_eq!(report_directive(&p, &pl, 0, true, false)["directive"], "stop");
        assert_eq!(report_directive(&p, &pl, 0, false, true)["directive"], "none");
        assert_eq!(report_directive(&p, &json!({}), 0, false, false)["directive"], "none");
    }
}
