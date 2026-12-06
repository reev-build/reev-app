//! Adaptive per-host timeouts.
//!
//! The fixed transport timeouts (connect 20 s, read 300 s) are a compromise: too long when a provider hangs on a
//! flaky mobile link, too short for a slow reasoning model. `TimeoutAdvisor` learns, per host, the time to first byte and
//! the longest silence between chunks, and proposes `connect` and `read` timeouts from their p95 with a safety
//! factor, clamped to floors and caps. With fewer than `min_samples` observations it returns the defaults.
//! `AdaptiveTransport` applies the advice by choosing among a few transports built for bucketed timeouts (ureq fixes
//! its timeouts at agent build time), and feeds every call back to the advisor.
use crate::transport::{HttpRequest, HttpTransport, TransportError};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct AdaptiveConfig {
    pub window: usize,
    pub min_samples: usize,
    pub connect_default: Duration,
    pub read_default: Duration,
    pub connect_range: (Duration, Duration),
    pub read_range: (Duration, Duration),
    /// Multiplier on the observed p95.
    pub factor: f64,
}
impl Default for AdaptiveConfig {
    fn default() -> Self {
        Self { window: 50, min_samples: 8, connect_default: Duration::from_secs(20), read_default: Duration::from_secs(300),
               connect_range: (Duration::from_secs(5), Duration::from_secs(30)), read_range: (Duration::from_secs(30), Duration::from_secs(600)), factor: 4.0 }
    }
}

#[derive(Default)]
struct Hist { ttfb: VecDeque<f64>, gap: VecDeque<f64> }
pub struct TimeoutAdvisor { cfg: AdaptiveConfig, m: Mutex<HashMap<String, Hist>> }

fn p95(v: &VecDeque<f64>) -> f64 {
    let mut s: Vec<f64> = v.iter().copied().collect();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    s[((s.len() as f64 * 0.95).ceil() as usize).clamp(1, s.len()) - 1]
}
fn clamp(d: Duration, r: (Duration, Duration)) -> Duration { d.max(r.0).min(r.1) }

impl TimeoutAdvisor {
    pub fn new() -> Self { Self::with_config(AdaptiveConfig::default()) }
    pub fn with_config(cfg: AdaptiveConfig) -> Self { Self { cfg, m: Default::default() } }
    /// One finished call: time to first byte and the longest silence between chunks (both ms). Failed calls with no
    /// byte count as the full timeout elsewhere, not here: only successful timings teach the advisor.
    pub fn observe(&self, host: &str, ttfb_ms: f64, max_gap_ms: f64) {
        let mut m = self.m.lock().unwrap_or_else(|e| e.into_inner());
        let h = m.entry(host.to_string()).or_default();
        for (q, v) in [(&mut h.ttfb, ttfb_ms), (&mut h.gap, max_gap_ms)] { q.push_back(v.max(0.0)); while q.len() > self.cfg.window { q.pop_front(); } }
    }
    /// `(connect, read)`.
    pub fn advise(&self, host: &str) -> (Duration, Duration) {
        let m = self.m.lock().unwrap_or_else(|e| e.into_inner());
        let Some(h) = m.get(host).filter(|h| h.ttfb.len() >= self.cfg.min_samples) else { return (self.cfg.connect_default, self.cfg.read_default) };
        let ms = |x: f64| Duration::from_millis((x * self.cfg.factor) as u64);
        // connect is bounded by the first-byte time (it includes DNS + TLS), read by the worst silence seen at any point
        (clamp(ms(p95(&h.ttfb) / 4.0).max(Duration::from_secs(5)), self.cfg.connect_range), clamp(ms(p95(&h.gap).max(p95(&h.ttfb))), self.cfg.read_range))
    }
}
impl Default for TimeoutAdvisor { fn default() -> Self { Self::new() } }

/// Bucket a timeout to the next of 5, 10, 20, 40, 80, 160, 320, 640 s so only a handful of transports exist.
pub fn bucket(d: Duration) -> Duration {
    let mut b = 5u64;
    while Duration::from_secs(b) < d && b < 640 { b *= 2; }
    Duration::from_secs(b)
}

pub fn host_of(url: &str) -> String { crate::timing::host_port(url).map(|(h, p)| format!("{h}:{p}")).unwrap_or_else(|| url.to_string()) }

/// Picks a transport per host from the advisor's bucketed advice and reports each call's timings back.
pub struct AdaptiveTransport {
    pub advisor: Arc<TimeoutAdvisor>,
    make: Box<dyn Fn(Duration, Duration) -> Arc<dyn HttpTransport> + Send + Sync>,
    pool: Mutex<HashMap<(u64, u64), Arc<dyn HttpTransport>>>,
}
impl AdaptiveTransport {
    pub fn new(advisor: Arc<TimeoutAdvisor>, make: impl Fn(Duration, Duration) -> Arc<dyn HttpTransport> + Send + Sync + 'static) -> Self { Self { advisor, make: Box::new(make), pool: Default::default() } }
    #[cfg(feature = "net")]
    pub fn ureq(advisor: Arc<TimeoutAdvisor>) -> Self { Self::new(advisor, |c, r| Arc::new(crate::transport::UreqTransport::with_timeouts(c, r))) }
    fn pick(&self, host: &str) -> Arc<dyn HttpTransport> {
        let (c, r) = self.advisor.advise(host);
        let key = (bucket(c).as_secs(), bucket(r).as_secs());
        self.pool.lock().unwrap_or_else(|e| e.into_inner()).entry(key).or_insert_with(|| (self.make)(Duration::from_secs(key.0), Duration::from_secs(key.1))).clone()
    }
}
impl HttpTransport for AdaptiveTransport {
    fn read_timeout_ms(&self, url: &str) -> Option<u64> {
        // The same advice `pick` uses, so the number reported is the number in force for this host.
        let (_connect, read) = self.advisor.advise(&host_of(url));
        Some(bucket(read).as_millis() as u64)
    }
    fn post_stream(&self, req: &HttpRequest, on_chunk: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), TransportError> {
        let host = host_of(req.url);
        let t = self.pick(&host);
        let t0 = Instant::now();
        let (mut first, mut last, mut max_gap) = (None::<f64>, t0, 0.0f64);
        let res = t.post_stream(req, &mut |c| {
            let now = Instant::now();
            if first.is_none() { first = Some(now.duration_since(t0).as_secs_f64() * 1000.0); } else { max_gap = max_gap.max(now.duration_since(last).as_secs_f64() * 1000.0); }
            last = now;
            on_chunk(c)
        });
        if res.is_ok() { if let Some(f) = first { self.advisor.observe(&host, f, max_gap); } }
        res
    }
}
