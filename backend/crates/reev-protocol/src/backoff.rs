//! Reconnect / retry schedules. Ground truth is the original app (`packages/ui/src/v4/`):
//!
//! * `conversationProjectionStore.ts`  `RUNTIME_RECYCLE_RETRY_DELAYS_MS = [250, 1000, 3000, 8000]`
//!   bounded: after the last delay the store gives up and shows an error until the user retries.
//! * `sessionsIndexStore.ts`
//!   `TRANSIENT_SUBSCRIBE_RETRY_DELAYS_MS = [250, 1000, 3000]` (bounded, then error),
//!   `ERROR_RECOVERY_RETRY_DELAYS_MS = [5000, 15000, 60000]` (unbounded: attempts past the end
//!   stay at the last delay),
//!   runtime restart: first restart in a burst reconnects immediately (0 ms), then
//!   `100 ms * 2^(n-1)` capped at `RUNTIME_RESTART_RECONNECT_MAX_DELAY_MS = 5000`; the burst
//!   counter resets after `RUNTIME_RESTART_BURST_RESET_MS = 30000` without a restart.
//!
//! These replace the old `RECONNECT_BACKOFF_S = [0,1,2,5,10,30]` seconds table, which had no
//! source in the original. The schedules are advice for clients (the server publishes them so
//! both sides agree and tests can pin them); the server itself never sleeps on them.
use std::time::Duration;

pub const CONVERSATION_RETRY_DELAYS_MS: &[u64] = &[250, 1_000, 3_000, 8_000];
pub const SESSIONS_INDEX_TRANSIENT_SUBSCRIBE_DELAYS_MS: &[u64] = &[250, 1_000, 3_000];
pub const SESSIONS_INDEX_ERROR_RECOVERY_DELAYS_MS: &[u64] = &[5_000, 15_000, 60_000];
pub const SESSIONS_INDEX_RESTART_RECONNECT_BASE_DELAY_MS: u64 = 100;
pub const SESSIONS_INDEX_RESTART_RECONNECT_MAX_DELAY_MS: u64 = 5_000;
pub const SESSIONS_INDEX_RESTART_BURST_RESET_MS: u64 = 30_000;

/// Which retry schedule applies to which topic family / failure class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryClass {
    /// `conversation/<id>`: runtime recycle / reconnect.
    Conversation,
    /// `sessions-index/<ws>`: transient subscribe failure (file-lock contention at cold start).
    SessionsIndexTransientSubscribe,
    /// `sessions-index/<ws>`: after the transient budget is spent and the store is in error.
    SessionsIndexErrorRecovery,
}

impl RetryClass {
    pub fn delays_ms(self) -> &'static [u64] {
        match self {
            Self::Conversation => CONVERSATION_RETRY_DELAYS_MS,
            Self::SessionsIndexTransientSubscribe => SESSIONS_INDEX_TRANSIENT_SUBSCRIBE_DELAYS_MS,
            Self::SessionsIndexErrorRecovery => SESSIONS_INDEX_ERROR_RECOVERY_DELAYS_MS,
        }
    }
    /// Whether attempts past the table keep using the last delay (original: error recovery only).
    pub fn unbounded(self) -> bool {
        matches!(self, Self::SessionsIndexErrorRecovery)
    }
    /// Delay before attempt number `attempt` (0-based). `None` = budget spent (stop, surface error).
    pub fn delay(self, attempt: usize) -> Option<Duration> {
        let t = self.delays_ms();
        let ms = if self.unbounded() {
            t.get(attempt.min(t.len() - 1))
        } else {
            t.get(attempt)
        };
        ms.map(|ms| Duration::from_millis(*ms))
    }
    /// Topic family for a topic string.
    pub fn for_topic(topic: &str) -> Option<Self> {
        if topic.starts_with("conversation/") {
            Some(Self::Conversation)
        } else if topic.starts_with("sessions-index/") {
            Some(Self::SessionsIndexTransientSubscribe)
        } else {
            None
        }
    }
}

/// sessions-index runtime-restart reconnect delay for the `burst_count`-th restart inside one
/// burst (0 = first restart: immediate).
pub fn sessions_index_restart_delay(burst_count: u32) -> Duration {
    if burst_count == 0 {
        return Duration::ZERO;
    }
    let ms = SESSIONS_INDEX_RESTART_RECONNECT_BASE_DELAY_MS
        .saturating_mul(1u64 << (burst_count - 1).min(16));
    Duration::from_millis(ms.min(SESSIONS_INDEX_RESTART_RECONNECT_MAX_DELAY_MS))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conversation_schedule_is_bounded_250_1000_3000_8000() {
        let c = RetryClass::Conversation;
        let got: Vec<u128> = (0..4).map(|i| c.delay(i).unwrap().as_millis()).collect();
        assert_eq!(got, [250, 1000, 3000, 8000]);
        assert!(c.delay(4).is_none());
    }
    #[test]
    fn sessions_index_schedules() {
        let t = RetryClass::SessionsIndexTransientSubscribe;
        assert_eq!(t.delay(2).unwrap().as_millis(), 3000);
        assert!(t.delay(3).is_none());
        let e = RetryClass::SessionsIndexErrorRecovery;
        assert_eq!(e.delay(0).unwrap().as_millis(), 5000);
        assert_eq!(e.delay(99).unwrap().as_millis(), 60000);
        let r: Vec<u128> = (0..9)
            .map(|n| sessions_index_restart_delay(n).as_millis())
            .collect();
        assert_eq!(r, [0, 100, 200, 400, 800, 1600, 3200, 5000, 5000]);
    }
    #[test]
    fn topic_routing() {
        assert_eq!(
            RetryClass::for_topic("conversation/s1"),
            Some(RetryClass::Conversation)
        );
        assert_eq!(RetryClass::for_topic("nope"), None);
    }
}
