//! Router observe (phase A) and advisory tiers (phase B). OFF by default, never changes routing.
//!
//! `ObservingModelClient` wraps any `ModelClient` (normally the `RoutingModelClient`) and writes one outcome record per
//! user turn: route, model, steps, tool errors, schema-invalid calls, escalation, tokens, latency, stop, and a coarse
//! outcome (`ok` / `struggled` / `failed`). No message content is stored. In the same record it keeps the tier the
//! advisory classifier *would* have chosen (T0..T3) next to the tier actually used, so the disagreement rate is visible
//! before anyone lets the router act on it (phase C is not built).
//! User signals (`retry_stronger`, `thumbs_up`, `thumbs_down`, `reasked`, `undo`) are recorded against a turn id with
//! `mark`; the "retry with stronger model" button is `mark(turn_id, "retry_stronger")`.
//! Stats: RPC `provider.routeStats`; enable with `provider.routeObserve.enable {enabled}`; mark with `provider.routeOutcome.mark {turnId,event}`.
use crate::routing::{Route, RoutePolicy, RoutingModelClient};
use reev_agent_core::traits::{ModelClient, ModelError, ModelEvent, ModelRequest, StopReason};
use reev_agent_core::types::{Cancel, Part, Role};
use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier { T0, T1, T2, T3 }
impl Tier {
    pub fn as_str(&self) -> &'static str { match self { Tier::T0 => "T0", Tier::T1 => "T1", Tier::T2 => "T2", Tier::T3 => "T3" } }
    pub fn up(self) -> Tier { match self { Tier::T0 => Tier::T1, Tier::T1 => Tier::T2, _ => Tier::T3 } }
}

/// Ordered ladder of `provider/model` candidates per tier. Empty by default (the user's providers are mapped later).
#[derive(Debug, Clone, Default)]
pub struct TierConfig { pub tiers: [Vec<String>; 4] }
impl TierConfig {
    pub fn tier_of_model(&self, model: &str) -> Option<Tier> {
        [Tier::T0, Tier::T1, Tier::T2, Tier::T3].into_iter().find(|t| self.tiers[*t as usize].iter().any(|m| m == model))
    }
}

/// Advisory classification: today's length/keyword signal plus session state (recent struggled turns bump one tier).
pub fn advise_tier(policy: &RoutePolicy, req: &ModelRequest, recent_struggles: usize) -> Tier {
    if req.tools.is_empty() { return Tier::T0; }
    if matches!(req.thought_level.as_deref(), Some("high") | Some("max")) { return Tier::T3; }
    let user_text = last_user_text(req);
    let lower = user_text.to_lowercase();
    let mut t = match policy.classify(req) {
        Route::Cheap => Tier::T0,
        Route::Hard => {
            let strong = user_text.chars().count() > policy.hard_chars || user_text.contains("```")
                || ["architecture", "refactor", "migrate", "race condition", "security", "prove"].iter().any(|k| lower.contains(k));
            if strong { Tier::T2 } else { Tier::T1 }
        }
    };
    if recent_struggles >= 2 { t = t.up(); }
    t
}

fn last_user_idx(req: &ModelRequest) -> Option<usize> {
    req.messages.iter().rposition(|m| m.role == Role::User && m.parts.iter().any(|p| matches!(p, Part::Text { .. })))
}
fn last_user_text(req: &ModelRequest) -> String { last_user_idx(req).map(|i| req.messages[i].text()).unwrap_or_default() }

#[derive(Debug, Clone)]
pub struct OutcomeRecord {
    pub turn_id: String,
    pub session_id: String,
    pub ts_ms: i64,
    pub route: String,
    pub provider_model: String,
    pub advised_tier: Tier,
    pub actual_tier: Option<Tier>,
    pub steps: u32,
    pub tool_errors: u32,
    pub schema_invalid: u32,
    pub escalated: bool,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub ttft_ms: Option<u64>,
    pub total_ms: u64,
    pub stop: String,
    pub error_kind: String,
    pub user_events: Vec<String>,
    pub outcome: &'static str,
}
impl OutcomeRecord {
    fn classify(&mut self) {
        let bad_user = self.user_events.iter().any(|e| matches!(e.as_str(), "retry_stronger" | "thumbs_down" | "reasked" | "undo"));
        self.outcome = if !self.error_kind.is_empty() || self.stop == "cancelled" { "failed" }
            else if self.escalated || self.tool_errors >= 2 || self.schema_invalid > 0 || bad_user { "struggled" } else { "ok" };
    }
    pub fn to_json(&self) -> Value {
        json!({"turnId": self.turn_id, "sessionId": self.session_id, "ts": self.ts_ms, "route": self.route, "model": self.provider_model,
            "advisedTier": self.advised_tier.as_str(), "actualTier": self.actual_tier.map(|t| t.as_str()), "steps": self.steps, "toolErrors": self.tool_errors,
            "schemaInvalid": self.schema_invalid, "escalated": self.escalated, "inputTokens": self.input_tokens, "outputTokens": self.output_tokens,
            "cacheReadTokens": self.cache_read_tokens, "ttftMs": self.ttft_ms, "totalMs": self.total_ms, "stop": self.stop, "errorKind": self.error_kind,
            "userEvents": self.user_events, "outcome": self.outcome})
    }
}

struct Open { rec: OutcomeRecord, started: std::time::Instant, first_route: String }
#[derive(Default)]
struct Inner { open: Option<Open>, done: VecDeque<OutcomeRecord>, per_session_struggles: BTreeMap<String, VecDeque<bool>> }

pub struct RouteObserver {
    enabled: AtomicBool,
    cap: usize,
    tiers: Mutex<TierConfig>,
    db: Mutex<Option<rusqlite::Connection>>,
    inner: Mutex<Inner>,
}
impl Default for RouteObserver { fn default() -> Self { Self::new() } }
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
fn now_ms() -> i64 { crate::usage::now_ms() }

impl RouteObserver {
    pub fn new() -> Self { Self { enabled: AtomicBool::new(false), cap: 2000, tiers: Default::default(), db: Default::default(), inner: Default::default() } }
    pub fn set_enabled(&self, on: bool) { self.enabled.store(on, Ordering::SeqCst) }
    pub fn enabled(&self) -> bool { self.enabled.load(Ordering::SeqCst) }
    pub fn set_tiers(&self, t: TierConfig) { *lock(&self.tiers) = t; }
    /// Persist finished records (local SQLite; same file as usage is fine). Records are written on close; they are not reloaded into memory after a restart (the table is the history).
    pub fn open_store(&self, path: &str) -> Result<(), String> {
        let c = rusqlite::Connection::open(path).map_err(|e| e.to_string())?;
        c.execute_batch("CREATE TABLE IF NOT EXISTS route_outcomes(turn_id TEXT PRIMARY KEY, ts INTEGER NOT NULL, json TEXT NOT NULL);").map_err(|e| e.to_string())?;
        *lock(&self.db) = Some(c);
        Ok(())
    }
    fn persist(&self, r: &OutcomeRecord) {
        if let Some(c) = lock(&self.db).as_ref() {
            let _ = c.execute("INSERT OR REPLACE INTO route_outcomes(turn_id, ts, json) VALUES (?1, ?2, ?3)", rusqlite::params![r.turn_id, r.ts_ms, r.to_json().to_string()]);
        }
    }
    fn finish_open(&self, g: &mut Inner) {
        if let Some(mut o) = g.open.take() {
            o.rec.total_ms = o.started.elapsed().as_millis() as u64;
            o.rec.classify();
            let q = g.per_session_struggles.entry(o.rec.session_id.clone()).or_default();
            q.push_back(o.rec.outcome != "ok");
            while q.len() > 5 { q.pop_front(); }
            self.persist(&o.rec);
            g.done.push_back(o.rec);
            while g.done.len() > self.cap { g.done.pop_front(); }
        }
    }
    /// Close the turn in progress (call at the end of a run; the next user turn also closes it).
    pub fn flush(&self) { let mut g = lock(&self.inner); self.finish_open(&mut g); }

    /// Record a user signal against a turn. Re-classifies the record.
    pub fn mark(&self, turn_id: &str, event: &str) -> Result<Value, String> {
        if !matches!(event, "retry_stronger" | "thumbs_up" | "thumbs_down" | "reasked" | "undo") { return Err(format!("unknown event {event}")); }
        let mut g = lock(&self.inner);
        if let Some(o) = g.open.as_mut().filter(|o| o.rec.turn_id == turn_id) {
            o.rec.user_events.push(event.to_string());
            return Ok(json!({"ok": true, "open": true}));
        }
        let r = g.done.iter_mut().rev().find(|r| r.turn_id == turn_id).ok_or("unknown turn")?;
        r.user_events.push(event.to_string());
        r.classify();
        let r = r.clone();
        drop(g);
        self.persist(&r);
        Ok(json!({"ok": true, "outcome": r.outcome}))
    }
    pub fn records(&self) -> Vec<OutcomeRecord> { lock(&self.inner).done.iter().cloned().collect() }

    /// Per (model, route) rolling stats plus the advisory tier confusion matrix.
    pub fn stats(&self) -> Value {
        let g = lock(&self.inner);
        let mut by: BTreeMap<(String, String), Vec<&OutcomeRecord>> = BTreeMap::new();
        for r in g.done.iter() { by.entry((r.provider_model.clone(), r.route.clone())).or_default().push(r); }
        let pct = |mut v: Vec<u64>, p: f64| -> Option<u64> { if v.is_empty() { return None; } v.sort_unstable(); Some(v[((v.len() as f64 * p).ceil() as usize).clamp(1, v.len()) - 1]) };
        let rows: Vec<Value> = by.iter().map(|((m, route), v)| {
            let n = v.len() as f64;
            let c = |o: &str| v.iter().filter(|r| r.outcome == o).count();
            json!({"model": m, "route": route, "turns": v.len(), "ok": c("ok"), "struggled": c("struggled"), "failed": c("failed"),
                "okRate": c("ok") as f64 / n, "escalationRate": v.iter().filter(|r| r.escalated).count() as f64 / n,
                "schemaInvalidRate": v.iter().filter(|r| r.schema_invalid > 0).count() as f64 / n,
                "retryStrongerPresses": v.iter().filter(|r| r.user_events.iter().any(|e| e == "retry_stronger")).count(),
                "p50TotalMs": pct(v.iter().map(|r| r.total_ms).collect(), 0.5), "p90TotalMs": pct(v.iter().map(|r| r.total_ms).collect(), 0.9),
                "p50OutputTokens": pct(v.iter().map(|r| r.output_tokens).collect(), 0.5)})
        }).collect();
        let mut matrix: BTreeMap<String, u64> = BTreeMap::new();
        let (mut cmp, mut dis) = (0u64, 0u64);
        for r in g.done.iter() {
            if let Some(a) = r.actual_tier { cmp += 1; if a != r.advised_tier { dis += 1; } matrix.insert(format!("{}->{}", a.as_str(), r.advised_tier.as_str()), matrix.get(&format!("{}->{}", a.as_str(), r.advised_tier.as_str())).copied().unwrap_or(0) + 1); }
        }
        json!({"enabled": self.enabled(), "turns": g.done.len(), "open": g.open.is_some(), "models": rows,
            "advisory": {"compared": cmp, "disagree": dis, "disagreeRate": if cmp == 0 { 0.0 } else { dis as f64 / cmp as f64 }, "actualToAdvised": matrix}})
    }
    pub fn call(&self, method: &str, params: &Value) -> Result<Value, String> {
        match method {
            "provider.routeStats" => Ok(self.stats()),
            "provider.routeOutcome.list" => Ok(json!({"records": self.records().iter().rev().take(params["limit"].as_u64().unwrap_or(50) as usize).map(|r| r.to_json()).collect::<Vec<_>>()})),
            "provider.routeObserve.enable" => { self.set_enabled(params["enabled"].as_bool().ok_or("enabled must be a bool")?); Ok(self.stats()) }
            "provider.routeOutcome.mark" => self.mark(params["turnId"].as_str().ok_or("turnId required")?, params["event"].as_str().ok_or("event required")?),
            _ => Err(format!("unknown method {method}")),
        }
    }
}

pub struct ObservingModelClient {
    inner: Arc<dyn ModelClient>,
    routing: Option<Arc<RoutingModelClient>>,
    pub observer: Arc<RouteObserver>,
    policy: RoutePolicy,
    last_model: Arc<Mutex<Option<String>>>,
}
impl ObservingModelClient {
    /// `routing`, when the inner client is a `RoutingModelClient`, supplies route and model per step.
    pub fn new(inner: Arc<dyn ModelClient>, routing: Option<Arc<RoutingModelClient>>, observer: Arc<RouteObserver>) -> Self {
        let last_model: Arc<Mutex<Option<String>>> = Default::default();
        let policy = routing.as_ref().map(|r| r.policy.clone()).unwrap_or_default();
        if let Some(r) = &routing { let lm = last_model.clone(); r.on_route(move |_, m| *lock(&lm) = m.map(|s| s.to_string())); }
        Self { inner, routing, observer, policy, last_model }
    }
}
impl ModelClient for ObservingModelClient {
    fn stream_timeout_ms(&self) -> Option<u64> { self.inner.stream_timeout_ms() }
    fn last_call_timings(&self) -> Option<(u64, u64)> { self.inner.last_call_timings() }
    fn context_window(&self, model: Option<&str>, selection: Option<&Value>) -> Option<u64> { self.inner.context_window(model, selection) }
    fn stream(&self, req: &ModelRequest, cancel: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        if !self.observer.enabled() { return self.inner.stream(req, cancel, emit); }
        let uidx = last_user_idx(req);
        let turn_id = uidx.map(|i| req.messages[i].id.clone()).unwrap_or_default();
        let session = req.messages.first().map(|m| m.id.clone()).unwrap_or_default();
        let tool_errors = uidx.map(|i| req.messages[i + 1..].iter().flat_map(|m| m.parts.iter()).filter(|p| matches!(p, Part::ToolResult { is_error: true, .. })).count() as u32).unwrap_or(0);
        {
            let mut g = lock(&self.observer.inner);
            if g.open.as_ref().map(|o| o.rec.turn_id != turn_id).unwrap_or(false) { self.observer.finish_open(&mut g); }
            if g.open.is_none() {
                let struggles = g.per_session_struggles.get(&session).map(|q| q.iter().filter(|b| **b).count()).unwrap_or(0);
                let advised = advise_tier(&self.policy, req, struggles);
                g.open = Some(Open { started: std::time::Instant::now(), first_route: String::new(), rec: OutcomeRecord {
                    turn_id: turn_id.clone(), session_id: session, ts_ms: now_ms(), route: String::new(), provider_model: String::new(), advised_tier: advised, actual_tier: None,
                    steps: 0, tool_errors: 0, schema_invalid: 0, escalated: false, input_tokens: 0, output_tokens: 0, cache_read_tokens: 0, ttft_ms: None, total_ms: 0,
                    stop: String::new(), error_kind: String::new(), user_events: vec![], outcome: "ok" } });
            }
        }
        let mut schema_bad = 0u32;
        let (mut inp, mut out, mut cr) = (0u64, 0u64, 0u64);
        let res = self.inner.stream(req, cancel, &mut |ev| {
            match &ev {
                ModelEvent::ToolCall(c) if c.input.get("_arguments_error").is_some() => schema_bad += 1,
                ModelEvent::Usage(u) => { inp += u.input_tokens; out += u.output_tokens; cr += u.cache_read_tokens; }
                _ => {}
            }
            emit(ev)
        });
        let route = self.routing.as_ref().and_then(|r| r.last_route()).map(|r| if r == Route::Cheap { "cheap" } else { "hard" }).unwrap_or("direct").to_string();
        let model = lock(&self.last_model).clone().or_else(|| req.model.clone()).unwrap_or_else(|| "default".into());
        let tiers = lock(&self.observer.tiers).clone();
        let timings = self.inner.last_call_timings();
        let mut g = lock(&self.observer.inner);
        if let Some(o) = g.open.as_mut() {
            let r = &mut o.rec;
            r.steps += 1;
            r.tool_errors = r.tool_errors.max(tool_errors);
            r.schema_invalid += schema_bad;
            r.input_tokens += inp; r.output_tokens += out; r.cache_read_tokens += cr;
            if r.ttft_ms.is_none() { r.ttft_ms = timings.map(|t| t.0); }
            if o.first_route.is_empty() { o.first_route = route.clone(); }
            if route != o.first_route { r.escalated = true; }
            r.route = route;
            r.provider_model = model.clone();
            r.actual_tier = tiers.tier_of_model(&model).or(match r.route.as_str() { "cheap" => Some(Tier::T0), "hard" => Some(Tier::T1), _ => None });
            match &res {
                Ok(s) => r.stop = format!("{s:?}").to_lowercase(),
                Err(e) => { r.error_kind = e.kind.clone(); r.stop = "error".into(); }
            }
        }
        res
    }
}
