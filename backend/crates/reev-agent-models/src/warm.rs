//! Cache session warming. Provider prompt caches expire after a TTL of inactivity (Anthropic: 5 min by default).
//! `WarmingClient` remembers the last request of each conversation and, shortly before the TTL runs out, replays it
//! with a tiny output cap. The prefix is identical, so the call is a cache read (cheap) that renews the TTL.
//! Pings are bounded (`max_pings`) so an abandoned session does not keep paying forever.
use crate::core_adapter::CoreModelClient;
use reev_agent_core::traits::{ModelClient, ModelError, ModelEvent, ModelRequest, StopReason};
use reev_agent_core::types::Cancel;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub struct WarmConfig {
    pub cache_ttl_ms: u64,
    /// Ping when idle for this fraction of the TTL.
    pub ping_at: f64,
    /// Pings per idle period (reset by real activity).
    pub max_pings: u32,
    pub ping_max_tokens: u64,
    /// Skip warming prompts smaller than this many bytes of serialized messages (too small to be cached anyway).
    pub min_prompt_bytes: usize,
}
impl Default for WarmConfig { fn default() -> Self { Self { cache_ttl_ms: 5 * 60_000, ping_at: 0.9, max_pings: 2, ping_max_tokens: 16, min_prompt_bytes: 4096 } } }

struct Entry { req: ModelRequest, last_ms: u64, pings: u32, bytes: usize }

pub struct WarmingClient {
    inner: Arc<CoreModelClient>,
    pub cfg: WarmConfig,
    entries: Mutex<HashMap<String, Entry>>,
    pings_sent: Mutex<u64>,
    stop: Arc<AtomicBool>,
    on_ping: Mutex<Option<Arc<dyn Fn(&str) + Send + Sync>>>,
}

fn now_ms() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) }

impl WarmingClient {
    pub fn new(inner: Arc<CoreModelClient>, cfg: WarmConfig) -> Self { Self { inner, cfg, entries: Default::default(), pings_sent: Default::default(), stop: Arc::new(AtomicBool::new(false)), on_ping: Default::default() } }
    /// Called with the conversation key (first message id of the request) after each keepalive ping: the provider
    /// cache was touched, so cache-idle time restarts there.
    pub fn set_on_ping(&self, f: Arc<dyn Fn(&str) + Send + Sync>) { *self.on_ping.lock().unwrap_or_else(|e| e.into_inner()) = Some(f); }
    pub fn pings_sent(&self) -> u64 { *self.pings_sent.lock().unwrap_or_else(|e| e.into_inner()) }
    fn key(req: &ModelRequest) -> String { req.messages.first().map(|m| m.id.clone()).unwrap_or_default() }
    /// Forget a conversation (session closed).
    pub fn forget(&self, first_message_id: &str) { self.entries.lock().unwrap_or_else(|e| e.into_inner()).remove(first_message_id); }

    /// Send due keepalive pings; returns how many were sent. `now_ms` is injectable for tests.
    pub fn tick(&self, now_ms: u64) -> usize {
        let due: Vec<(String, ModelRequest)> = {
            let mut g = self.entries.lock().unwrap_or_else(|e| e.into_inner());
            let thr = (self.cfg.cache_ttl_ms as f64 * self.cfg.ping_at) as u64;
            g.iter_mut().filter(|(_, e)| e.bytes >= self.cfg.min_prompt_bytes && e.pings < self.cfg.max_pings && now_ms.saturating_sub(e.last_ms) >= thr)
                .map(|(k, e)| { e.pings += 1; e.last_ms = now_ms; (k.clone(), e.req.clone()) }).collect()
        };
        let mut n = 0;
        let hook = self.on_ping.lock().unwrap_or_else(|e| e.into_inner()).clone();
        for (k, req) in due {
            let cancel: Cancel = Arc::new(AtomicBool::new(false));
            // errors are ignored: a failed ping only means the cache may expire
            let _ = self.inner.stream_limited(&req, &cancel, &mut |_| {}, Some(self.cfg.ping_max_tokens));
            n += 1;
            if let Some(h) = &hook { h(&k); }
            *self.pings_sent.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        }
        n
    }
    /// Background thread that calls `tick` every `every_secs`. Stops when the returned handle's `stop` is called or the client is dropped.
    pub fn spawn(self: &Arc<Self>, every_secs: u64) {
        let w = Arc::downgrade(self);
        let stop = self.stop.clone();
        std::thread::spawn(move || {
            loop {
                for _ in 0..every_secs.max(1) * 10 {
                    if stop.load(Ordering::Relaxed) { return; }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                match w.upgrade() { Some(c) => { c.tick(now_ms()); } None => return }
            }
        });
    }
    pub fn stop(&self) { self.stop.store(true, Ordering::Relaxed); }
}
impl Drop for WarmingClient { fn drop(&mut self) { self.stop.store(true, Ordering::Relaxed); } }

impl ModelClient for WarmingClient {
    fn stream_timeout_ms(&self) -> Option<u64> { self.inner.stream_timeout_ms() }
    fn last_call_timings(&self) -> Option<(u64, u64)> { self.inner.last_call_timings() }
    fn context_window(&self, model: Option<&str>, selection: Option<&serde_json::Value>) -> Option<u64> { self.inner.context_window(model, selection) }
    fn stream(&self, req: &ModelRequest, cancel: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        let res = self.inner.stream(req, cancel, emit);
        if res.is_ok() {
            // Remember the request that would reproduce the current cached prefix (the one just sent).
            let bytes = req.messages.iter().map(|m| m.parts.len() * 64 + m.text().len()).sum::<usize>() + req.system.as_ref().map_or(0, |s| s.len());
            self.entries.lock().unwrap_or_else(|e| e.into_inner()).insert(Self::key(req), Entry { req: req.clone(), last_ms: now_ms(), pings: 0, bytes });
        }
        res
    }
}

impl reev_agent_core::traits::ModelMiddleware for WarmingClient {
    fn forget_session(&self, first_message_id: &str) {
        self.forget(first_message_id)
    }
}
