//! Per-peer exponential backoff for failed hub-token authentication (F10). Device-token
//! auth rate-limits inside `DeviceAuthStore::authenticate`; this covers the hub-token path.
//! Memory is bounded (`cap` peers); the token comparison itself stays constant-time and is
//! untouched — the limiter only decides whether an attempt is admitted for comparison.
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

struct Fail {
    count: u32,
    not_before: Instant,
}

pub struct AuthRateLimiter {
    st: Mutex<HashMap<String, Fail>>,
    base: Duration,
    max: Duration,
    cap: usize,
    now: Box<dyn Fn() -> Instant + Send + Sync>,
}

impl AuthRateLimiter {
    /// 1s base penalty, doubling per consecutive failure, capped at 60s; 1024 peers tracked.
    pub fn new() -> Self {
        Self::with(Duration::from_secs(1), Duration::from_secs(60), 1024)
    }
    pub fn with(base: Duration, max: Duration, cap: usize) -> Self {
        Self { st: Mutex::new(HashMap::new()), base, max, cap, now: Box::new(Instant::now) }
    }
    /// Test clock.
    pub fn with_clock(base: Duration, max: Duration, cap: usize, now: Box<dyn Fn() -> Instant + Send + Sync>) -> Self {
        Self { st: Mutex::new(HashMap::new()), base, max, cap, now }
    }

    /// Default policy by bind address: limiting is on for any non-loopback bind.
    pub fn for_bind(addr: &std::net::SocketAddr) -> Option<Self> {
        (!addr.ip().is_loopback()).then(Self::new)
    }

    /// May this peer attempt a hub-token authentication right now?
    pub fn admit(&self, peer: &str) -> bool {
        let st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        match st.get(peer) {
            Some(f) => (self.now)() >= f.not_before,
            None => true,
        }
    }

    /// Record a failed attempt: the penalty doubles per consecutive failure, capped at `max`.
    pub fn record_failure(&self, peer: &str) {
        let now = (self.now)();
        let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        if st.len() >= self.cap && !st.contains_key(peer) {
            // bounded memory: drop expired entries first, then the soonest-to-expire one
            st.retain(|_, f| f.not_before > now);
            if st.len() >= self.cap {
                if let Some(k) = st.iter().min_by_key(|(_, f)| f.not_before).map(|(k, _)| k.clone()) {
                    st.remove(&k);
                }
            }
        }
        let f = st.entry(peer.to_string()).or_insert(Fail { count: 0, not_before: now });
        f.count = f.count.saturating_add(1);
        let shift = (f.count - 1).min(20);
        let delay = (self.base * 2u32.saturating_pow(shift)).min(self.max);
        f.not_before = now + delay;
    }

    /// A successful authentication clears the peer's penalty.
    pub fn record_success(&self, peer: &str) {
        self.st.lock().unwrap_or_else(|e| e.into_inner()).remove(peer);
    }

    /// Peers currently tracked (test/introspection).
    pub fn tracked(&self) -> usize {
        self.st.lock().unwrap_or_else(|e| e.into_inner()).len()
    }
}

impl Default for AuthRateLimiter {
    fn default() -> Self {
        Self::new()
    }
}
