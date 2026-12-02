//! Runaway tool-loop early stopping (delta L).
//!
//! Watches the sequence of tool calls inside one turn and refuses calls that form a
//! runaway pattern, before they execute. A refused call is recorded by the engine as an
//! error tool result, so the history stays valid and the model can read why it was stopped.
//!
//! Patterns (each with a configurable threshold):
//!   * the identical call (name + arguments) `max_consecutive` times in a row;
//!   * the identical call `max_total` times anywhere in the sliding window;
//!   * a two-call alternation repeated three times (A B A B A B): the classic
//!     edit-fails-revert-edit loop where no single call repeats back to back.
//!
//! The guard never executes, denies permission, or touches files; it only refuses and
//! explains. Legitimate repetition below the thresholds is unaffected. The thresholds
//! trade missed loops (higher values) against false blocks of real retries (lower values);
//! 3/6 matches the "stuck" signals in the paper's escalation detector (same call 3 times).

use crate::types::ToolCall;
use std::collections::{HashMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopGuardConfig {
    /// Block when the identical call appears this many times in a row.
    pub max_consecutive: usize,
    /// Block when the identical call reaches this many uses inside the window.
    pub max_total: usize,
    /// Sliding window size (calls) for `max_total` and alternation detection.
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
    sigs: VecDeque<u64>,
    counts: HashMap<u64, usize>,
    streak_sig: u64,
    streak: usize,
    /// Blocks issued so far this turn; later blocks use firmer wording.
    blocks: usize,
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

impl LoopGuard {
    pub fn new(cfg: LoopGuardConfig) -> Self {
        Self { cfg, ..Default::default() }
    }

    /// Record a proposed call. Returns `Some(reason)` when the call must NOT run; the
    /// reason is written for the model (the engine makes it the tool result).
    pub fn check(&mut self, call: &ToolCall) -> Option<String> {
        let sig = signature(call);
        if sig == self.streak_sig {
            self.streak += 1;
        } else {
            self.streak_sig = sig;
            self.streak = 1;
        }
        *self.counts.entry(sig).or_insert(0) += 1;
        self.sigs.push_back(sig);
        while self.sigs.len() > self.cfg.window {
            if let Some(old) = self.sigs.pop_front() {
                if let Some(c) = self.counts.get_mut(&old) {
                    *c = c.saturating_sub(1);
                }
            }
        }
        let total = self.counts.get(&sig).copied().unwrap_or(0);
        // A B A B A B: the last six calls alternate between exactly two signatures.
        let n = self.sigs.len();
        let pingpong = n >= 6 && {
            let s: Vec<u64> = self.sigs.iter().copied().collect();
            s[n - 6] == s[n - 4] && s[n - 4] == s[n - 2] && s[n - 5] == s[n - 3] && s[n - 3] == s[n - 1] && s[n - 6] != s[n - 5]
        };
        let why = if self.streak >= self.cfg.max_consecutive {
            format!("the identical call was attempted {} times in a row", self.streak)
        } else if total >= self.cfg.max_total {
            format!("the identical call was attempted {total} times in this turn")
        } else if pingpong {
            "two calls alternated three times without progress".to_string()
        } else {
            return None;
        };
        self.blocks += 1;
        let firm = if self.blocks > 1 { " This loop was already blocked once; stop retrying it and change approach or report what is blocking progress." } else { "" };
        Some(format!(
            "[loop guard] Stopped a runaway tool loop: {why}. The repeated calls are not producing new information. Re-read the goal, choose a different action, or explain the blocker to the user.{firm}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn call(name: &str, x: i64) -> ToolCall {
        ToolCall { id: format!("c{x}"), name: name.into(), input: json!({"x": x}) }
    }

    #[test]
    fn third_identical_call_is_blocked() {
        let mut g = LoopGuard::default();
        assert!(g.check(&call("Read", 1)).is_none());
        assert!(g.check(&call("Read", 1)).is_none());
        let r = g.check(&call("Read", 1));
        assert!(r.is_some());
        assert!(r.unwrap().contains("3 times in a row"));
        // and it keeps blocking while the model retries
        assert!(g.check(&call("Read", 1)).is_some());
    }

    #[test]
    fn distinct_calls_and_below_threshold_pass() {
        let mut g = LoopGuard::default();
        for i in 0..20 {
            assert!(g.check(&call("Read", i)).is_none());
        }
        // two identical, then a different one resets the streak
        assert!(g.check(&call("Bash", 7)).is_none());
        assert!(g.check(&call("Bash", 7)).is_none());
        assert!(g.check(&call("Read", 8)).is_none());
        assert!(g.check(&call("Bash", 7)).is_none());
    }

    #[test]
    fn total_cap_catches_interleaved_repeats() {
        let mut g = LoopGuard::default();
        let mut blocked = false;
        for i in 0..12 {
            let unique = call("Grep", 100 + i);
            if g.check(&unique).is_some() {
                blocked = true;
            }
            if g.check(&call("Bash", 42)).is_some() {
                blocked = true;
            }
        }
        assert!(blocked, "the 6th interleaved repeat should be blocked");
    }

    #[test]
    fn pingpong_is_blocked_at_six() {
        let mut g = LoopGuard::default();
        assert!(g.check(&call("Edit", 1)).is_none());
        assert!(g.check(&call("Bash", 2)).is_none());
        assert!(g.check(&call("Edit", 1)).is_none());
        assert!(g.check(&call("Bash", 2)).is_none());
        assert!(g.check(&call("Edit", 1)).is_none());
        let r = g.check(&call("Bash", 2));
        assert!(r.is_some(), "A B A B A B should be blocked");
        assert!(r.unwrap().contains("alternated"));
    }

    #[test]
    fn same_name_different_args_are_different_calls() {
        let mut g = LoopGuard::default();
        assert!(g.check(&call("Read", 1)).is_none());
        assert!(g.check(&call("Read", 2)).is_none());
        assert!(g.check(&call("Read", 3)).is_none());
        assert!(g.check(&call("Read", 4)).is_none());
    }
}
