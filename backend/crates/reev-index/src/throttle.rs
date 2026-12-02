//! Leading + trailing fan-out throttle, one window per session (sessions-index-fanout-throttle.ts).
//! Time is injected: callers pass `now_ms` and call [`FanoutThrottle::poll`] when
//! [`FanoutThrottle::next_deadline`] elapses (replaces TS setTimeout/clearTimeout).
use std::collections::HashMap;

/// Workflow progress fan-out window: progress inside a window merges into one end-of-window publish (<= 4 Hz).
pub const WORKFLOW_PROGRESS_INDEX_FANOUT_MS: u64 = 250;

#[derive(Debug)]
struct Window {
    pending: bool,
    deadline: u64,
}

#[derive(Debug)]
pub struct FanoutThrottle {
    windows: HashMap<String, Window>,
    window_ms: u64,
}

impl Default for FanoutThrottle {
    fn default() -> Self {
        Self::new(WORKFLOW_PROGRESS_INDEX_FANOUT_MS)
    }
}

impl FanoutThrottle {
    pub fn new(window_ms: u64) -> Self {
        Self { windows: HashMap::new(), window_ms }
    }

    /// High-frequency publish request. Returns true when the caller must publish NOW (leading edge);
    /// inside an open window it only marks pending.
    pub fn request(&mut self, session_id: &str, now_ms: u64) -> bool {
        if let Some(w) = self.windows.get_mut(session_id) {
            w.pending = true;
            return false;
        }
        self.windows.insert(session_id.to_string(), Window { pending: false, deadline: now_ms + self.window_ms });
        true
    }

    /// Any immediate publish already carried the merged progress: clear pending, keep limiting.
    pub fn note_published(&mut self, session_id: &str) {
        if let Some(w) = self.windows.get_mut(session_id) {
            w.pending = false;
        }
    }

    pub fn clear_session(&mut self, session_id: &str) {
        self.windows.remove(session_id);
    }

    pub fn clear(&mut self) {
        self.windows.clear();
    }

    pub fn next_deadline(&self) -> Option<u64> {
        self.windows.values().map(|w| w.deadline).min()
    }

    /// Process every window whose deadline <= now. Returns sessions to publish (trailing edge),
    /// sorted by session id for determinism. A window with pending work is renewed first
    /// (publish may call back `note_published`), an idle one is closed.
    pub fn poll(&mut self, now_ms: u64) -> Vec<String> {
        let mut due: Vec<String> = self.windows.iter().filter(|(_, w)| w.deadline <= now_ms).map(|(k, _)| k.clone()).collect();
        due.sort();
        let mut publish = vec![];
        for id in due {
            let w = self.windows.get_mut(&id).expect("due window exists");
            if !w.pending {
                self.windows.remove(&id);
                continue;
            }
            w.pending = false;
            w.deadline = now_ms + self.window_ms;
            publish.push(id);
        }
        publish
    }
}
