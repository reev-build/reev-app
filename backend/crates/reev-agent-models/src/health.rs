//! Per-provider health score and score-ordered failover.
//!
//! The breaker answers "may I call this provider now". The score answers "which provider should I prefer": an EWMA of
//! call success and of time to first token, decayed toward neutral while a provider is idle so an old bad streak heals.
//! Request-class errors (auth, bad request, context overflow, config) and cancellations say nothing about the
//! provider and are not recorded. Rate limits count as a half failure (alive, but busy).
//!
//! `FailoverClient` tries a list of `provider/model` candidates best score first. The choice is sticky for one user
//! turn (prompt caches are per model, so flipping inside a tool loop throws the cache away); it only moves on after a
//! provider-class failure that produced no output, and never replays a call that already streamed something.
use reev_agent_core::traits::{ModelClient, ModelError, ModelEvent, ModelRequest, StopReason};
use reev_agent_core::types::{Cancel, Part, Role};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub struct ScoreConfig {
    /// EWMA weight of the newest sample.
    pub alpha: f64,
    /// Time to first token at or below this is "fast" (no latency penalty).
    pub fast_ttfb_ms: f64,
    /// Time to first token at or above this halves the score.
    pub slow_ttfb_ms: f64,
    /// Idle half-life: the distance to the neutral score halves every this many ms without a sample.
    pub heal_half_life_ms: f64,
    /// Candidates below this are skipped unless every candidate is below it.
    pub min_score: f64,
}
impl Default for ScoreConfig {
    fn default() -> Self { Self { alpha: 0.2, fast_ttfb_ms: 2_000.0, slow_ttfb_ms: 20_000.0, heal_half_life_ms: 600_000.0, min_score: 0.3 } }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Outcome { Ok { ttfb_ms: u64 }, RateLimited, Failed }

#[derive(Debug, Clone)]
struct Stat { success: f64, ttfb_ms: f64, samples: u64, at_ms: i64 }

pub struct HealthBoard {
    cfg: ScoreConfig,
    clock: Arc<dyn Fn() -> i64 + Send + Sync>,
    m: Mutex<HashMap<String, Stat>>,
}
fn now_ms() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

impl HealthBoard {
    pub fn new() -> Self { Self::with_config(ScoreConfig::default()) }
    pub fn with_config(cfg: ScoreConfig) -> Self { Self { cfg, clock: Arc::new(now_ms), m: Default::default() } }
    pub fn with_clock(mut self, c: impl Fn() -> i64 + Send + Sync + 'static) -> Self { self.clock = Arc::new(c); self }

    fn healed(&self, s: &Stat, now: i64) -> (f64, f64) {
        let keep = 0.5f64.powf(((now - s.at_ms).max(0) as f64) / self.cfg.heal_half_life_ms);
        (1.0 - (1.0 - s.success) * keep, s.ttfb_ms * keep + self.cfg.fast_ttfb_ms * (1.0 - keep))
    }
    pub fn record(&self, provider: &str, o: Outcome) {
        let now = (self.clock)();
        let mut m = lock(&self.m);
        let a = self.cfg.alpha;
        let cur = m.get(provider).cloned().unwrap_or(Stat { success: 1.0, ttfb_ms: self.cfg.fast_ttfb_ms, samples: 0, at_ms: now });
        let (succ, ttfb) = self.healed(&cur, now);
        let (s, t) = match o {
            Outcome::Ok { ttfb_ms } => (1.0, ttfb_ms as f64),
            Outcome::RateLimited => (0.5, ttfb),
            Outcome::Failed => (0.0, ttfb),
        };
        m.insert(provider.to_string(), Stat { success: succ * (1.0 - a) + s * a, ttfb_ms: ttfb * (1.0 - a) + t * a, samples: cur.samples + 1, at_ms: now });
    }
    fn score_of(&self, s: &Stat, now: i64) -> f64 {
        let (succ, ttfb) = self.healed(s, now);
        let span = (self.cfg.slow_ttfb_ms - self.cfg.fast_ttfb_ms).max(1.0);
        let slow = ((ttfb - self.cfg.fast_ttfb_ms) / span).clamp(0.0, 1.0);
        (succ * (1.0 - 0.5 * slow)).clamp(0.0, 1.0)
    }
    /// 0..=1; an unseen provider scores 1.0 (no evidence against it).
    pub fn score(&self, provider: &str) -> f64 {
        let now = (self.clock)();
        lock(&self.m).get(provider).map_or(1.0, |s| self.score_of(s, now))
    }
    /// Stable sort, best score first; ties keep the caller's order (the user's preference order).
    pub fn rank(&self, candidates: &[String]) -> Vec<String> {
        let mut v: Vec<(usize, f64, &String)> = candidates.iter().enumerate().map(|(i, c)| (i, self.score(provider_of(c)), c)).collect();
        // scores within 0.02 count as equal so noise does not reshuffle the user's order
        v.sort_by(|a, b| if (a.1 - b.1).abs() < 0.02 { a.0.cmp(&b.0) } else { b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal) });
        v.into_iter().map(|x| x.2.clone()).collect()
    }
    pub fn snapshot(&self) -> Vec<Value> {
        let now = (self.clock)();
        let m = lock(&self.m);
        let mut ids: Vec<&String> = m.keys().collect();
        ids.sort();
        ids.into_iter().map(|k| { let s = &m[k]; let (succ, ttfb) = self.healed(s, now); json!({"providerId":k,"score":self.score_of(s, now),"successRate":succ,"ttfbMs":ttfb.round(),"samples":s.samples}) }).collect()
    }
    pub fn call(&self, method: &str, _args: &Value) -> Result<Value, String> {
        match method { "provider.health.scores" => Ok(json!({"providers": self.snapshot()})), _ => Err(format!("unknown method {method}")) }
    }
}
impl Default for HealthBoard { fn default() -> Self { Self::new() } }

fn provider_of(candidate: &str) -> &str { candidate.split_once('/').or_else(|| candidate.split_once(':')).map(|x| x.0).unwrap_or(candidate) }

/// Errors that mean the provider (not the request) is unwell.
pub fn provider_class(kind: &str) -> bool { matches!(kind, "unavailable" | "network" | "stream" | "timeout" | "circuit_open") }

fn outcome_of(res: &Result<StopReason, ModelError>, cancelled: bool, ttfb_ms: u64) -> Option<Outcome> {
    match res {
        Ok(StopReason::Cancelled) => None,
        _ if cancelled => None,
        Ok(_) => Some(Outcome::Ok { ttfb_ms }),
        Err(e) if e.kind == "rate_limited" => Some(Outcome::RateLimited),
        Err(e) if provider_class(&e.kind) && e.kind != "circuit_open" => Some(Outcome::Failed),
        Err(_) => None,
    }
}

/// Records every call's outcome and time to first event on the board. Put it below the failover client.
pub struct ScoredClient { inner: Arc<dyn ModelClient>, pub board: Arc<HealthBoard> }
impl ScoredClient { pub fn new(inner: Arc<dyn ModelClient>, board: Arc<HealthBoard>) -> Self { Self { inner, board } } }
impl ModelClient for ScoredClient {
    fn stream_timeout_ms(&self) -> Option<u64> { self.inner.stream_timeout_ms() }
    fn last_call_timings(&self) -> Option<(u64, u64)> { self.inner.last_call_timings() }
    fn stream(&self, req: &ModelRequest, cancel: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        let key = crate::breaker::provider_key(req);
        if crate::mock::is_mock(&key) { return self.inner.stream(req, cancel, emit); }
        let t0 = std::time::Instant::now();
        let mut first: Option<u64> = None;
        let res = self.inner.stream(req, cancel, &mut |ev| { if first.is_none() { first = Some(t0.elapsed().as_millis() as u64); } emit(ev) });
        if let Some(o) = outcome_of(&res, cancel.load(Ordering::SeqCst), first.unwrap_or_else(|| t0.elapsed().as_millis() as u64)) { self.board.record(&key, o); }
        res
    }
}

/// Identity of the current user turn: index of the latest user text message and the message count before it.
fn turn_key(req: &ModelRequest) -> (usize, String) {
    let i = req.messages.iter().rposition(|m| m.role == Role::User && m.parts.iter().any(|p| matches!(p, Part::Text { .. }))).unwrap_or(0);
    (i, req.messages.get(i).map(|m| m.text()).unwrap_or_default())
}

pub struct FailoverClient {
    inner: Arc<dyn ModelClient>,
    candidates: Vec<String>,
    board: Arc<HealthBoard>,
    /// (turn, chosen candidate) so a tool loop keeps one model (and one prompt cache).
    sticky: Mutex<Option<((usize, String), String)>>,
    on_failover: Mutex<Vec<Box<dyn Fn(&str, &str, &str) + Send + Sync>>>,
}
impl FailoverClient {
    pub fn new(inner: Arc<dyn ModelClient>, candidates: Vec<String>, board: Arc<HealthBoard>) -> Self {
        Self { inner, candidates, board, sticky: Mutex::new(None), on_failover: Default::default() }
    }
    /// `(from, to, error kind)` on every move to another candidate.
    pub fn on_failover(&self, f: impl Fn(&str, &str, &str) + Send + Sync + 'static) { lock(&self.on_failover).push(Box::new(f)); }
    fn order(&self, turn: &(usize, String)) -> Vec<String> {
        let mut ranked = self.board.rank(&self.candidates);
        if let Some((t, c)) = lock(&self.sticky).as_ref() {
            if t == turn && self.board.score(provider_of(c)) >= self.board.cfg.min_score { ranked.retain(|x| x != c); ranked.insert(0, c.clone()); return ranked; }
        }
        let healthy: Vec<String> = ranked.iter().filter(|c| self.board.score(provider_of(c)) >= self.board.cfg.min_score).cloned().collect();
        if healthy.is_empty() { ranked } else { healthy.into_iter().chain(ranked.into_iter().filter(|c| self.board.score(provider_of(c)) < self.board.cfg.min_score)).collect() }
    }
}
impl ModelClient for FailoverClient {
    fn stream_timeout_ms(&self) -> Option<u64> { self.inner.stream_timeout_ms() }
    fn last_call_timings(&self) -> Option<(u64, u64)> { self.inner.last_call_timings() }
    fn stream(&self, req: &ModelRequest, cancel: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        if self.candidates.is_empty() { return self.inner.stream(req, cancel, emit); }
        let turn = turn_key(req);
        let order = self.order(&turn);
        let mut last_err = None;
        for (i, cand) in order.iter().enumerate() {
            let mut r = req.clone();
            r.model = Some(cand.clone());
            r.model_selection = None;
            let mut emitted = false;
            let res = self.inner.stream(&r, cancel, &mut |ev| { emitted = true; emit(ev) });
            match res {
                Err(e) if !emitted && provider_class(&e.kind) && i + 1 < order.len() && !cancel.load(Ordering::SeqCst) => {
                    for f in lock(&self.on_failover).iter() { f(cand, &order[i + 1], &e.kind); }
                    last_err = Some(e);
                }
                other => { if other.is_ok() { *lock(&self.sticky) = Some((turn, cand.clone())); } return other; }
            }
        }
        Err(last_err.unwrap_or(ModelError { kind: "unavailable".into(), message: "no provider candidates".into(), retryable: true }))
    }
}
