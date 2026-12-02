use std::time::Duration;

pub const MAX_UNEXPECTED_RESTARTS: u32 = 3;
pub const RESTART_BACKOFF_BASE_MS: u64 = 1_000;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum RestartDecision {
    Restart { attempt: u32, delay: Duration },
    GiveUp { attempts: u32 },
}

/// §46.9: at most 3 recoveries, linear backoff 1s,2s,3s; a successful ready resets the burst.
#[derive(Debug, Default)]
pub struct RestartPolicy {
    count: u32,
}

impl RestartPolicy {
    pub fn on_unexpected_exit(&mut self) -> RestartDecision {
        if self.count >= MAX_UNEXPECTED_RESTARTS {
            return RestartDecision::GiveUp {
                attempts: self.count,
            };
        }
        self.count += 1;
        RestartDecision::Restart {
            attempt: self.count,
            delay: Duration::from_millis(RESTART_BACKOFF_BASE_MS * u64::from(self.count)),
        }
    }
    pub fn on_ready(&mut self) {
        self.count = 0;
    }
    pub fn count(&self) -> u32 {
        self.count
    }
}
