//! Per-task routing: cheap model for light turns, strong model for hard ones.
//!
//! Prompt caches are per model, so flipping models inside one user turn throws the cache away. The route is therefore a
//! pure function of the latest user message (identical for every tool-loop step of that turn), with one deliberate
//! exception: a failed tool result on a cheap route escalates to the hard model.
use reev_agent_core::traits::{ModelClient, ModelError, ModelEvent, ModelRequest, StopReason};
use reev_agent_core::types::{Cancel, Part, Role};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route { Cheap, Hard }

#[derive(Debug, Clone)]
pub struct RoutePolicy {
    /// `provider/model` strings understood by the provider directory. `None` keeps the request's own model.
    pub cheap_model: Option<String>,
    pub hard_model: Option<String>,
    /// Reasoning level forced on cheap turns (usually "disabled").
    pub cheap_thought_level: Option<String>,
    /// User prompts longer than this are hard.
    pub hard_chars: usize,
    /// User prompts shorter than this and without hard keywords are cheap.
    pub cheap_chars: usize,
    pub hard_keywords: Vec<String>,
    pub escalate_on_tool_error: bool,
    /// If the cheap model fails before producing anything (bad model id, auth, 4xx), rerun on the hard model.
    pub failover_to_hard: bool,
}
impl Default for RoutePolicy {
    fn default() -> Self {
        Self {
            cheap_model: None, hard_model: None, cheap_thought_level: Some("disabled".into()), hard_chars: 2000, cheap_chars: 240,
            hard_keywords: ["refactor", "architecture", "design", "debug", "investigate", "why ", "implement", "migrate", "plan", "optimi", "security", "race condition", "prove", "bug", "fix"]
                .iter().map(|s| s.to_string()).collect(),
            escalate_on_tool_error: true, failover_to_hard: true,
        }
    }
}

impl RoutePolicy {
    /// Deterministic classification of one request.
    pub fn classify(&self, req: &ModelRequest) -> Route {
        if req.tools.is_empty() { return Route::Cheap; } // utility calls: titles, summaries
        if matches!(req.thought_level.as_deref(), Some("high") | Some("max")) { return Route::Hard; }
        let user = req.messages.iter().rev().find(|m| m.role == Role::User && m.parts.iter().any(|p| matches!(p, Part::Text { .. })));
        let text = user.map(|m| m.text()).unwrap_or_default();
        let lower = text.to_lowercase();
        let base = if text.chars().count() > self.hard_chars || text.contains("```") || self.hard_keywords.iter().any(|k| lower.contains(k.as_str())) {
            Route::Hard
        } else if text.chars().count() <= self.cheap_chars { Route::Cheap } else { Route::Hard };
        if base == Route::Cheap && self.escalate_on_tool_error {
            let last_failed = req.messages.last().is_some_and(|m| m.parts.iter().any(|p| matches!(p, Part::ToolResult { is_error: true, .. })));
            if last_failed { return Route::Hard; }
        }
        base
    }
}

pub struct RoutingModelClient {
    inner: Arc<dyn ModelClient>,
    pub policy: RoutePolicy,
    last: Mutex<Option<Route>>,
    #[allow(clippy::type_complexity)] // route observers
    on_route: Mutex<Vec<Box<dyn Fn(Route, Option<&str>) + Send + Sync>>>,
}
impl RoutingModelClient {
    pub fn new(inner: Arc<dyn ModelClient>, policy: RoutePolicy) -> Self { Self { inner, policy, last: Mutex::new(None), on_route: Default::default() } }
    pub fn last_route(&self) -> Option<Route> { *self.last.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn on_route(&self, f: impl Fn(Route, Option<&str>) + Send + Sync + 'static) { self.on_route.lock().unwrap_or_else(|e| e.into_inner()).push(Box::new(f)); }
    fn apply(&self, req: &ModelRequest, route: Route) -> ModelRequest {
        let mut r = req.clone();
        let m = if route == Route::Cheap { &self.policy.cheap_model } else { &self.policy.hard_model };
        if let Some(m) = m { r.model = Some(m.clone()); r.model_selection = None; }
        if route == Route::Cheap { if let Some(l) = &self.policy.cheap_thought_level { r.thought_level = Some(l.clone()); } }
        r
    }
}
impl ModelClient for RoutingModelClient {
    fn stream_timeout_ms(&self) -> Option<u64> { self.inner.stream_timeout_ms() }
    fn last_call_timings(&self) -> Option<(u64, u64)> { self.inner.last_call_timings() }
    // NOTE: resolves the requested model's window; a cheap-route rewrite can make the actual window smaller.
    fn context_window(&self, model: Option<&str>, selection: Option<&serde_json::Value>) -> Option<u64> { self.inner.context_window(model, selection) }
    fn stream(&self, req: &ModelRequest, cancel: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        // No cheap model configured: nothing to route, pass through untouched (keeps the user's explicit choice).
        if self.policy.cheap_model.is_none() { return self.inner.stream(req, cancel, emit); }
        let route = self.policy.classify(req);
        *self.last.lock().unwrap_or_else(|e| e.into_inner()) = Some(route);
        let routed = self.apply(req, route);
        for f in self.on_route.lock().unwrap_or_else(|e| e.into_inner()).iter() { f(route, routed.model.as_deref()); }
        let mut emitted = false;
        let res = self.inner.stream(&routed, cancel, &mut |ev| { emitted = true; emit(ev) });
        match res {
            Err(e) if route == Route::Cheap && !emitted && self.policy.failover_to_hard && e.kind != "cancelled" => {
                *self.last.lock().unwrap_or_else(|e| e.into_inner()) = Some(Route::Hard);
                let hard = self.apply(req, Route::Hard);
                let mut hard = hard;
                hard.thought_level = req.thought_level.clone();
                self.inner.stream(&hard, cancel, emit)
            }
            other => other,
        }
    }
}
