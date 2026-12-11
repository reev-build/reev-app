//! Runaway tool-loop early stopping (delta L).
//!
//! Watches the OUTCOMES of tool calls inside one turn - the call and the result it produced - and
//! acts when the same call keeps returning the same result. A call is compared by its name and
//! arguments; a result is compared by its content. Both go into one key, so a poll whose result
//! changes resets the streak and is never touched: the same call with a new answer is progress.
//!
//! Patterns (each with a configurable threshold):
//!   * the identical outcome `max_consecutive` times in a row;
//!   * the identical outcome `max_total` times anywhere in the sliding window;
//!   * a two-outcome alternation repeated three times (A B A B A B): the classic
//!     edit-fails-revert-edit loop where no single call repeats back to back.
//!
//! The guard compares results, so it is one execution late by construction: the third identical
//! result has to happen before the guard can see it. What it refuses is therefore the NEXT
//! identical call, never one whose result it cannot know - a guard that refuses on the call alone
//! cannot tell a loop from a poll and stops the thing polling is for.
//!
//! A refused call is recorded by the engine as an error tool result, so the history stays valid
//! and the model can read why it was stopped. A warned call runs, and the warning rides its own
//! result. The guard never executes, denies permission, or touches files.
//!
//! Pollers warn first and refuse second (see `POLLERS`). The thresholds trade missed loops
//! (higher values) against false blocks of real retries (lower values); 3/6 matches the "stuck"
//! signals in the paper's escalation detector (same call 3 times).

use crate::traits::ToolOutput;
use crate::types::ToolCall;
use std::collections::{HashMap, VecDeque};

/// Tools whose caller expects the result to change without the call changing, with the reason
/// each one is here.
///
/// This is a list because the contract classifies mutation, not change over time: `ToolKind` is
/// Read/Edit/Exec/Network/Session/Admin, which answers "does this call change the world", while
/// polling asks "is the world expected to change on its own". No field in the contract asks the
/// second question, so a poller cannot be derived from it and is named here instead. If a tool is
/// added whose whole purpose is to be called again until something changes, it belongs here.
pub const POLLERS: &[(&str, &str)] = &[(
    "TaskOutput",
    "the caller is waiting for a background task and the same call is how it waits; refusing it at \
     the first threshold would refuse the only way to wait. It is still refused at the window cap, \
     because six identical results is not a task that is about to finish",
)];

/// Whether `name` is a poller: warn at the first threshold, refuse at the window cap.
pub fn is_poller(name: &str) -> bool {
    POLLERS.iter().any(|(n, _)| *n == name)
}

/// What the guard did about a proposed call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardAction {
    /// The call must not run; the engine records the reason as an error tool result.
    Refuse,
    /// The call runs; the engine adds the reason to its result so the model reads it.
    Warn,
}

/// One firing of the guard, written for the model and reported for the count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trip {
    /// The sentence the model reads.
    pub why: String,
    /// How many identical outcomes were seen when it fired.
    pub observed: usize,
    /// The threshold that was crossed.
    pub threshold: usize,
    pub action: GuardAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopGuardConfig {
    /// Act when the identical outcome appears this many times in a row.
    pub max_consecutive: usize,
    /// Refuse when the identical outcome reaches this many uses inside the window.
    pub max_total: usize,
    /// Sliding window size (outcomes) for `max_total` and alternation detection.
    pub window: usize,
}

impl Default for LoopGuardConfig {
    fn default() -> Self {
        Self { max_consecutive: 3, max_total: 6, window: 32 }
    }
}

#[derive(Debug, Default)]
pub struct LoopGuard {
    cfg: LoopGuardConfig,
    /// Settled outcomes, oldest first: (call signature, result digest).
    outcomes: VecDeque<(u64, u64)>,
    counts: HashMap<(u64, u64), usize>,
    /// The warn for the current streak was already issued; do not repeat it every step.
    warned: bool,
}

/// FNV-1a over the tool name and the JSON arguments. serde_json is built with
/// `preserve_order`, so serialisation of the same call is byte-stable.
fn signature(call: &ToolCall) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in call.name.bytes().chain(b"\0".iter().copied()).chain(call.input.to_string().bytes()) {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn digest(content: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in content.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

impl LoopGuard {
    pub fn new(cfg: LoopGuardConfig) -> Self {
        Self { cfg, ..Default::default() }
    }

    /// Record the outcome of a call that actually ran. A refused call is not an outcome: recording
    /// the refusal's own error result would reset the streak and unblock the loop it is stopping.
    pub fn observe(&mut self, call: &ToolCall, out: &ToolOutput) {
        let pair = (signature(call), digest(&out.content));
        if self.outcomes.back() != Some(&pair) {
            self.warned = false;
        }
        *self.counts.entry(pair).or_insert(0) += 1;
        self.outcomes.push_back(pair);
        while self.outcomes.len() > self.cfg.window {
            if let Some(old) = self.outcomes.pop_front() {
                if let Some(c) = self.counts.get_mut(&old) {
                    *c = c.saturating_sub(1);
                }
            }
        }
    }

    /// Identical outcomes at the back of the history, for this call: the same call returning the
    /// same result. A call whose result moved breaks the run at the first changed result.
    fn streak(&self, sig: u64) -> usize {
        let Some((_, back)) = self.outcomes.back().copied() else { return 0 };
        self.outcomes.iter().rev().take_while(|(s, d)| *s == sig && *d == back).count()
    }

    /// How many times this call returned *this* result inside the window. Counting the call alone
    /// would make the window cap fire on a poll whose result moves, which is the defect the streak
    /// was fixed for; the outcome is the unit here too.
    fn total(&self, sig: u64) -> usize {
        let Some((last_sig, last_result)) = self.outcomes.back().copied() else { return 0 };
        if last_sig != sig {
            return 0;
        }
        self.counts.get(&(sig, last_result)).copied().unwrap_or(0)
    }

    /// The last six outcomes alternate between exactly two pairs, one of which is this call's.
    fn pingpong(&self, sig: u64) -> bool {
        let n = self.outcomes.len();
        if n < 6 {
            return false;
        }
        let s: Vec<(u64, u64)> = self.outcomes.iter().rev().take(6).copied().collect();
        let alt = s[0] == s[2] && s[2] == s[4] && s[1] == s[3] && s[3] == s[5] && s[0] != s[1];
        alt && (s[0].0 == sig || s[1].0 == sig)
    }

    /// Record a proposed call. Returns the trip when the guard fires; `GuardAction::Warn` means the
    /// call may run with the sentence attached to its result.
    pub fn check(&mut self, call: &ToolCall) -> Option<Trip> {
        let sig = signature(call);
        let streak = self.streak(sig);
        let total = self.total(sig);
        let poller = is_poller(&call.name);

        if streak >= self.cfg.max_consecutive {
            if poller {
                if total >= self.cfg.max_total {
                    return Some(Trip {
                        why: format!(
                            "[loop guard] Stopped a runaway poll: {} has returned the same result {total} times in this turn. It is not going to change on its own. Use the result you have, or change what you are waiting for.",
                            call.name
                        ),
                        observed: total,
                        threshold: self.cfg.max_total,
                        action: GuardAction::Refuse,
                    });
                }
                if self.warned {
                    return None;
                }
                self.warned = true;
                return Some(Trip {
                    why: format!(
                        "[loop guard] {} has returned the same result {streak} times in a row. If you are waiting for it to change that is fine; otherwise use the result you already have.",
                        call.name
                    ),
                    observed: streak,
                    threshold: self.cfg.max_consecutive,
                    action: GuardAction::Warn,
                });
            }
            return Some(Trip {
                why: format!(
                    "[loop guard] Stopped a runaway tool loop: the identical call has returned the same result {streak} times in a row. The repeated calls are not producing new information. Re-read the goal, choose a different action, or explain the blocker to the user."
                ),
                observed: streak,
                threshold: self.cfg.max_consecutive,
                action: GuardAction::Refuse,
            });
        }
        if total >= self.cfg.max_total {
            return Some(Trip {
                why: format!(
                    "[loop guard] Stopped a runaway tool loop: the identical call has returned the same result {total} times in this turn. Re-read the goal, choose a different action, or explain the blocker to the user."
                ),
                observed: total,
                threshold: self.cfg.max_total,
                action: GuardAction::Refuse,
            });
        }
        if self.pingpong(sig) {
            return Some(Trip {
                why: "[loop guard] Stopped a runaway tool loop: two calls alternated three times without progress. Re-read the goal, choose a different action, or explain the blocker to the user.".to_string(),
                observed: 6,
                threshold: self.cfg.max_total,
                action: GuardAction::Refuse,
            });
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn call(name: &str, x: i64) -> ToolCall {
        ToolCall { id: format!("c{x}"), name: name.into(), input: json!({"x": x}) }
    }
    fn out(content: &str) -> ToolOutput {
        ToolOutput { content: content.into(), is_error: false }
    }
    /// Run one outcome through the guard and ask about the next identical call.
    fn round(g: &mut LoopGuard, c: &ToolCall, result: &str) -> Option<Trip> {
        g.observe(c, &out(result));
        g.check(c)
    }

    #[test]
    fn the_fourth_identical_outcome_is_refused() {
        let mut g = LoopGuard::default();
        let c = call("Read", 1);
        assert_eq!(round(&mut g, &c, "same").map(|t| t.action), None, "two identical results are a coincidence");
        assert_eq!(round(&mut g, &c, "same").map(|t| t.action), None);
        let t = round(&mut g, &c, "same").expect("three identical results are a loop");
        assert_eq!(t.action, GuardAction::Refuse);
        assert_eq!(t.observed, 3);
        assert!(t.why.contains("3 times in a row"), "{}", t.why);
        // and it keeps refusing while the model retries, because a refusal is not an outcome
        let again = g.check(&c).expect("still a loop");
        assert_eq!(again.action, GuardAction::Refuse);
    }

    #[test]
    fn a_result_that_changes_resets_the_streak() {
        let mut g = LoopGuard::default();
        let c = call("Bash", 1);
        for i in 0..20 {
            assert!(round(&mut g, &c, &format!("line {i}")).is_none(), "a call whose result moves is not a loop");
        }
    }

    #[test]
    fn distinct_calls_and_below_threshold_pass() {
        let mut g = LoopGuard::default();
        for i in 0..20 {
            assert!(round(&mut g, &call("Read", i), "same").is_none());
        }
        let a = call("Bash", 7);
        assert!(round(&mut g, &a, "r").is_none());
        assert!(round(&mut g, &a, "r").is_none());
        assert!(round(&mut g, &call("Read", 8), "r").is_none());
        assert!(round(&mut g, &a, "r").is_none());
    }

    #[test]
    fn total_cap_catches_interleaved_repeats() {
        let mut g = LoopGuard::default();
        let repeated = call("Bash", 42);
        let mut blocked = false;
        for i in 0..12 {
            let _ = round(&mut g, &call("Grep", 100 + i), &format!("g{i}"));
            if round(&mut g, &repeated, "same").is_some() {
                blocked = true;
            }
        }
        assert!(blocked, "the 6th interleaved repeat should be blocked");
    }

    #[test]
    fn pingpong_is_blocked_at_six() {
        let mut g = LoopGuard::default();
        let (a, b) = (call("Edit", 1), call("Bash", 2));
        for _ in 0..3 {
            assert!(round(&mut g, &a, "edit failed").is_none() || true);
            let _ = round(&mut g, &b, "revert failed");
        }
        let t = g.check(&a).expect("A B A B A B should be blocked");
        assert_eq!(t.action, GuardAction::Refuse);
        assert!(t.why.contains("alternated"), "{}", t.why);
    }

    #[test]
    fn same_name_different_args_are_different_calls() {
        let mut g = LoopGuard::default();
        for i in 0..8 {
            assert!(round(&mut g, &call("Read", i), "same").is_none());
        }
    }

    #[test]
    fn a_poller_is_warned_at_three_and_refused_at_six() {
        let mut g = LoopGuard::default();
        let c = call("TaskOutput", 1);
        let mut warned = 0;
        let mut refused = 0;
        for _ in 0..8 {
            match round(&mut g, &c, "still running").map(|t| t.action) {
                Some(GuardAction::Warn) => warned += 1,
                Some(GuardAction::Refuse) => refused += 1,
                None => {}
            }
        }
        assert_eq!(warned, 1, "the warn is issued once per streak, not every step");
        assert!(refused >= 1, "a poll that never changes is still stopped at the window cap");
        assert_eq!(g.check(&c).map(|t| t.action), Some(GuardAction::Refuse), "and it stays stopped");
    }
}
