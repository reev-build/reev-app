//! Per-provider circuit breaker and rate-limit gate, with a UI-readable health state.
//!
//! Wrap any `ModelClient` (normally the `CoreModelClient`, below the usage recorder so rejected calls are not billed).
//! * Closed: calls go through. `failure_threshold` consecutive failed calls (5xx, timeouts, network, broken streams;
//!   each already went through the client's own retries) open the circuit.
//! * Open: calls fail at once with kind `circuit_open` (not retryable) and the seconds left, so the app does not hammer a
//!   provider that is down and the UI can say so. After the cool-down the circuit goes half-open.
//! * Half-open: exactly one probe call is let through. Success closes the circuit; failure reopens it with a doubled cool-down.
//! * RateLimited: a 429/503 that carried a wait (`(retry after Ns)` in the message, set from Retry-After and the rate-limit
//!   headers) blocks that provider until the time has passed. Rate limits are not health failures.
//! * Errors about the request (auth, bad request, context overflow, config) say nothing about provider health: they neither
//!   count as failures nor keep a half-open probe pending (the provider answered).
use reev_agent_core::traits::{ModelClient, ModelError, ModelEvent, ModelRequest, StopReason};
use reev_agent_core::types::Cancel;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub struct BreakerConfig {
    /// Consecutive failed calls that open the circuit. Each call already includes the client's own retries.
    pub failure_threshold: u32,
    pub base_cooldown_ms: i64,
    pub max_cooldown_ms: i64,
    /// A provider-supplied wait longer than this is clamped (a bogus Retry-After must not lock a provider for a day).
    pub max_rate_limit_ms: i64,
}
impl Default for BreakerConfig {
    fn default() -> Self { Self { failure_threshold: 3, base_cooldown_ms: 30_000, max_cooldown_ms: 300_000, max_rate_limit_ms: 600_000 } }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthState { Closed, Open, HalfOpen, RateLimited }
impl HealthState {
    pub fn as_str(self) -> &'static str {
        match self { Self::Closed => "closed", Self::Open => "open", Self::HalfOpen => "half_open", Self::RateLimited => "rate_limited" }
    }
}

#[derive(Debug, Clone)]
pub struct ProviderHealth {
    pub provider: String,
    pub state: HealthState,
    pub consecutive_failures: u32,
    /// When calls are allowed again (open / rate limited), ms since epoch.
    pub retry_at_ms: Option<i64>,
    pub retry_in_ms: Option<i64>,
    pub last_error_kind: Option<String>,
    pub last_error: Option<String>,
    pub last_ok_ms: Option<i64>,
    /// How many times the circuit has opened since the last success.
    pub trips: u32,
}
impl ProviderHealth {
    pub fn to_json(&self) -> Value {
        let (level, code) = match self.state {
            HealthState::Closed if self.consecutive_failures == 0 => ("ok", "ok"),
            HealthState::Closed => ("warn", "degraded"),
            HealthState::HalfOpen => ("warn", "probing"),
            HealthState::RateLimited => ("warn", "rate_limited"),
            HealthState::Open => ("error", "circuit_open"),
        };
        json!({"providerId":self.provider,"state":self.state.as_str(),"level":level,"code":code,"consecutiveFailures":self.consecutive_failures,
               "retryAtMs":self.retry_at_ms,"retryInMs":self.retry_in_ms,"lastErrorKind":self.last_error_kind,"lastError":self.last_error,
               "lastOkMs":self.last_ok_ms,"trips":self.trips})
    }
}

#[derive(Debug, Clone)]
struct Entry {
    state: HealthState,
    failures: u32,
    until_ms: i64,
    cooldown_ms: i64,
    probe_in_flight: bool,
    last_error: Option<(String, String)>,
    last_ok_ms: Option<i64>,
    trips: u32,
}
impl Entry {
    fn new(cfg: &BreakerConfig) -> Self { Self { state: HealthState::Closed, failures: 0, until_ms: 0, cooldown_ms: cfg.base_cooldown_ms, probe_in_flight: false, last_error: None, last_ok_ms: None, trips: 0 } }
}

enum Admit { Go { probe: bool }, Reject(ModelError) }

type Listener = Box<dyn Fn(&ProviderHealth) + Send + Sync>;

pub struct BreakerClient {
    inner: Arc<dyn ModelClient>,
    cfg: BreakerConfig,
    clock: Arc<dyn Fn() -> i64 + Send + Sync>,
    map: Mutex<HashMap<String, Entry>>,
    listeners: Mutex<Vec<Listener>>,
}

fn now_ms() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

/// Provider key of a request: `modelSelection.providerId`, else the `provider/model` prefix of `model`, else "default".
pub fn provider_key(req: &ModelRequest) -> String {
    if let Some(p) = req.model_selection.as_ref().and_then(|s| s["providerId"].as_str()).filter(|p| !p.is_empty()) { return p.into(); }
    if let Some((p, _)) = req.model.as_deref().and_then(|m| m.split_once(':').or_else(|| m.split_once('/'))) { return p.into(); }
    "default".into()
}
/// The wait the adapter appended to an error message: "... (retry after 12s)".
pub fn retry_after_ms(message: &str) -> Option<i64> {
    let i = message.rfind("(retry after ")?;
    let rest = &message[i + 13..];
    let secs: i64 = rest[..rest.find("s)")?].trim().parse().ok()?;
    Some(secs.max(0) * 1000)
}

impl BreakerClient {
    pub fn new(inner: Arc<dyn ModelClient>) -> Self { Self::with_config(inner, BreakerConfig::default()) }
    pub fn with_config(inner: Arc<dyn ModelClient>, cfg: BreakerConfig) -> Self { Self { inner, cfg, clock: Arc::new(now_ms), map: Default::default(), listeners: Default::default() } }
    /// Replace the clock (tests, or a monotonic source).
    pub fn with_clock(mut self, c: impl Fn() -> i64 + Send + Sync + 'static) -> Self { self.clock = Arc::new(c); self }
    /// Called on every state change of any provider (closed -> open, open -> half-open, ...). Keep it quick.
    pub fn on_change(&self, f: impl Fn(&ProviderHealth) + Send + Sync + 'static) { lock(&self.listeners).push(Box::new(f)); }

    fn view(&self, key: &str, e: &Entry, now: i64) -> ProviderHealth {
        let waiting = matches!(e.state, HealthState::Open | HealthState::RateLimited) && e.until_ms > now;
        ProviderHealth { provider: key.into(), state: e.state, consecutive_failures: e.failures, retry_at_ms: waiting.then_some(e.until_ms),
            retry_in_ms: waiting.then(|| e.until_ms - now), last_error_kind: e.last_error.as_ref().map(|x| x.0.clone()), last_error: e.last_error.as_ref().map(|x| x.1.clone()),
            last_ok_ms: e.last_ok_ms, trips: e.trips }
    }
    fn notify(&self, h: &ProviderHealth) { for l in lock(&self.listeners).iter() { l(h); } }

    /// Health of every provider seen so far, sorted by id.
    pub fn snapshot(&self) -> Vec<ProviderHealth> {
        let now = (self.clock)();
        let m = lock(&self.map);
        let mut v: Vec<ProviderHealth> = m.iter().map(|(k, e)| self.view(k, e, now)).collect();
        v.sort_by(|a, b| a.provider.cmp(&b.provider));
        v
    }
    pub fn health(&self, provider: &str) -> Option<ProviderHealth> {
        let now = (self.clock)();
        lock(&self.map).get(provider).map(|e| self.view(provider, e, now))
    }
    /// Manual "try again now": closes the circuit for one provider.
    pub fn reset(&self, provider: &str) {
        let h = { let mut m = lock(&self.map); let Some(e) = m.get_mut(provider) else { return }; let was = e.state; *e = Entry::new(&self.cfg); (was != HealthState::Closed).then(|| self.view(provider, e, (self.clock)())) };
        if let Some(h) = h { self.notify(&h); }
    }
    /// RPC surface: `provider.health` and `provider.health.reset {providerId}`.
    pub fn call(&self, method: &str, args: &Value) -> Result<Value, String> {
        match method {
            "provider.health" => Ok(json!({"providers":self.snapshot().iter().map(|h| h.to_json()).collect::<Vec<_>>()})),
            "provider.health.reset" => { self.reset(args["providerId"].as_str().ok_or("providerId is required")?); Ok(json!({"ok":true})) }
            m => Err(format!("unknown method {m}")),
        }
    }

    fn admit(&self, key: &str) -> Admit {
        let now = (self.clock)();
        let mut changed = None;
        let out = {
            let mut m = lock(&self.map);
            let e = m.entry(key.into()).or_insert_with(|| Entry::new(&self.cfg));
            match e.state {
                HealthState::Closed => Admit::Go { probe: false },
                HealthState::RateLimited if now >= e.until_ms => { e.state = HealthState::Closed; changed = Some(self.view(key, e, now)); Admit::Go { probe: false } }
                HealthState::RateLimited => {
                    let secs = ((e.until_ms - now) as f64 / 1000.0).ceil() as i64;
                    Admit::Reject(ModelError { kind: "rate_limited".into(), retryable: false, message: format!("{key} asked us to wait: rate limited, try again in {secs}s (retry after {secs}s)") })
                }
                HealthState::Open if now < e.until_ms => {
                    let secs = ((e.until_ms - now) as f64 / 1000.0).ceil() as i64;
                    Admit::Reject(ModelError { kind: "circuit_open".into(), retryable: false, message: format!("{key} is unavailable after repeated errors; trying again automatically in {secs}s (circuit open) (retry after {secs}s)") })
                }
                HealthState::Open | HealthState::HalfOpen if e.probe_in_flight => {
                    Admit::Reject(ModelError { kind: "circuit_half_open".into(), retryable: false, message: format!("{key} is being checked after an outage; one request is already testing it") })
                }
                HealthState::Open | HealthState::HalfOpen => {
                    let was = e.state;
                    e.state = HealthState::HalfOpen;
                    e.probe_in_flight = true;
                    if was != HealthState::HalfOpen { changed = Some(self.view(key, e, now)); }
                    Admit::Go { probe: true }
                }
            }
        };
        if let Some(h) = changed { self.notify(&h); }
        out
    }

    fn record(&self, key: &str, probe: bool, res: &Result<StopReason, ModelError>, cancelled: bool) {
        let now = (self.clock)();
        let mut changed = None;
        {
            let mut m = lock(&self.map);
            let e = m.entry(key.into()).or_insert_with(|| Entry::new(&self.cfg));
            if probe { e.probe_in_flight = false; }
            let before = e.state;
            match res {
                Ok(StopReason::Cancelled) => {} // the user left: says nothing about the provider
                _ if cancelled => {}
                Ok(_) => { e.failures = 0; e.trips = 0; e.cooldown_ms = self.cfg.base_cooldown_ms; e.state = HealthState::Closed; e.last_ok_ms = Some(now); e.last_error = None; }
                Err(err) => match err.kind.as_str() {
                    "unavailable" | "network" | "stream" | "timeout" => {
                        e.last_error = Some((err.kind.clone(), err.message.clone()));
                        e.failures += 1;
                        let provider_wait = retry_after_ms(&err.message).unwrap_or(0).min(self.cfg.max_rate_limit_ms);
                        if before == HealthState::HalfOpen {
                            e.cooldown_ms = (e.cooldown_ms * 2).min(self.cfg.max_cooldown_ms);
                            e.state = HealthState::Open; e.trips += 1; e.until_ms = now + e.cooldown_ms.max(provider_wait);
                        } else if e.failures >= self.cfg.failure_threshold {
                            e.state = HealthState::Open; e.trips += 1; e.until_ms = now + e.cooldown_ms.max(provider_wait);
                        }
                    }
                    "gate" => { // the provider refused this client: out of rotation at once, no failure counting
                        e.last_error = Some((err.kind.clone(), err.message.clone()));
                        let wait = crate::gate::tag_code(&err.message).and_then(crate::gate::Gate::from_code).map_or(self.cfg.max_cooldown_ms, |g| g.cooldown_ms());
                        e.state = HealthState::Open; e.trips += 1; e.until_ms = now + wait;
                    }
                    "rate_limited" => {
                        e.last_error = Some((err.kind.clone(), err.message.clone()));
                        // a rate limit proves the provider is alive: a half-open probe that got one closes the circuit
                        if before == HealthState::HalfOpen { e.state = HealthState::Closed; e.failures = 0; }
                        if let Some(wait) = retry_after_ms(&err.message).filter(|w| *w > 0) {
                            e.state = HealthState::RateLimited;
                            e.until_ms = now + wait.min(self.cfg.max_rate_limit_ms);
                        }
                    }
                    _ => { // auth / bad request / context overflow / config: the provider answered
                        if before == HealthState::HalfOpen { e.state = HealthState::Closed; e.failures = 0; e.trips = 0; e.cooldown_ms = self.cfg.base_cooldown_ms; }
                    }
                },
            }
            if e.state != before { changed = Some(self.view(key, e, now)); }
        }
        if let Some(h) = changed { self.notify(&h); }
    }
}

impl ModelClient for BreakerClient {
    fn stream_timeout_ms(&self) -> Option<u64> { self.inner.stream_timeout_ms() }
    fn stream(&self, req: &ModelRequest, cancel: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        let key = provider_key(req);
        if crate::mock::is_mock(&key) { return self.inner.stream(req, cancel, emit); }
        let probe = match self.admit(&key) { Admit::Reject(e) => return Err(e), Admit::Go { probe } => probe };
        let res = self.inner.stream(req, cancel, emit);
        self.record(&key, probe, &res, cancel.load(Ordering::SeqCst));
        res
    }
    fn last_call_timings(&self) -> Option<(u64, u64)> { self.inner.last_call_timings() }
}
