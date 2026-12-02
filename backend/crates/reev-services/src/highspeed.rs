//! Highspeed card service (channel `highspeed-card`): draw, share and accelerate with Coding Plan
//! speed cards. Port of `packages/services/src/highspeed/`.
//!
//! The TS service is promise-based; this port is synchronous with the draw running on a
//! background thread (`DrawSlot`), so a slow draw still lands for the next turn when the send
//! budget expires (spec §3 rules 6/12). Gates and auth resolvers are injected closures; the hub
//! wires them to the credential store (zcode JWT + Coding Plan OAuth token), TEAM identity
//! headers and the provider-runtime model catalog are not resolved in the hub yet (draws resolve
//! as PERSONAL with the gate defaults, same as the TS option defaults).

use crate::error::{ServiceError, ServiceResult};
use crate::oauth_providers::{HttpClient, HttpRequest};
use serde_json::{json, Map, Value};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

pub const CHANNEL: &str = "highspeed-card";
pub const COMMANDS: &[&str] = &["prepareTurn", "getSnapshot", "invalidateCard", "healthy"];

pub const HIGHSPEED_CARD_EXPIRED_PROVIDER_ERROR_CODE: &str = "3402";
/// Bounded request life; must exceed the 1s send budget so slow but legal draws still land.
pub const HIGHSPEED_REQUEST_TIMEOUT_MS: u64 = 20_000;
const DEFAULT_WAIT_BUDGET_MS: i64 = 1000;
const MOCK_DRAW_COOLDOWN_MS: i64 = 2 * 60_000;
const MOCK_CARD_LIFETIME_MS: i64 = 5 * 60_000;

fn inv<T>(msg: impl Into<String>) -> ServiceResult<T> {
    Err(ServiceError::Invalid(msg.into()))
}
fn net<T>(msg: impl Into<String>) -> ServiceResult<T> {
    Err(ServiceError::Network(msg.into()))
}
fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{FEFF}')
}

/// draw body provider whitelist values (`resolveHighspeedDrawProviderId`).
pub fn resolve_draw_provider_id(provider_id: &str) -> Option<&'static str> {
    match provider_id {
        "account:zai-individual-coding-plan" | "account:zai-team-coding-plan" => {
            Some("builtin:zai-coding-plan")
        }
        "account:bigmodel-individual-coding-plan" | "account:bigmodel-team-coding-plan" => {
            Some("builtin:bigmodel-coding-plan")
        }
        _ => None,
    }
}
/// Hidden built-in acceleration Provider per account Family (`resolveHighspeedProviderId`).
pub fn resolve_highspeed_provider_id(family: &str) -> ServiceResult<&'static str> {
    match family {
        "zai" => Ok("account:zai-highspeed-card"),
        "bigmodel" => Ok("account:bigmodel-highspeed-card"),
        _ => inv("highspeed family must be zai or bigmodel"),
    }
}

#[derive(Debug, Clone)]
pub struct CardSnapshot {
    pub card_id: String,
    pub task_id: String,
    pub provider: String,
    pub model: String,
    pub issued_at: i64,
    pub expires_at: i64,
}
impl CardSnapshot {
    fn to_json(&self) -> Value {
        json!({
            "cardId": self.card_id,
            "taskId": self.task_id,
            "provider": self.provider,
            "model": self.model,
            "issuedAt": self.issued_at,
            "expiresAt": self.expires_at,
        })
    }
}

#[derive(Debug, Clone)]
pub struct InferenceAuth {
    pub zcode_jwt: String,
    pub family: String,
    pub coding_plan_authorization: String,
    pub target_type: String,
    pub organization_id: Option<String>,
    pub project_id: Option<String>,
}

/// Coding Plan dual-JWT + Team identity headers (`buildHighspeedCodingPlanAuthHeaders`); draw and
/// accelerated inference share the exact same gateway credentials.
pub fn build_coding_plan_auth_headers(auth: &InferenceAuth) -> ServiceResult<Vec<(String, String)>> {
    let zcode_jwt = auth.zcode_jwt.trim();
    let plan = auth.coding_plan_authorization.trim();
    if zcode_jwt.is_empty() {
        return inv("highspeed request requires zcode jwt");
    }
    if plan.is_empty() {
        return inv("highspeed request requires Coding Plan jwt");
    }
    if auth.target_type == "TEAM" && (auth.organization_id.is_none() || auth.project_id.is_none()) {
        return inv("highspeed team request requires organization and project");
    }
    let bearer = |s: &str| {
        if s.to_ascii_lowercase().starts_with("bearer ") {
            s.to_string()
        } else {
            format!("Bearer {s}")
        }
    };
    let mut h = vec![
        ("Authorization".to_string(), bearer(zcode_jwt)),
        ("X-Bigmodel-Authorization".to_string(), bearer(plan)),
        ("Bigmodel-Target-Type".to_string(), auth.target_type.clone()),
    ];
    if auth.target_type == "TEAM" {
        h.push(("Bigmodel-Organization".to_string(), auth.organization_id.clone().unwrap_or_default()));
        h.push(("Bigmodel-Project".to_string(), auth.project_id.clone().unwrap_or_default()));
    }
    Ok(h)
}

/// One accelerated turn's selection + dynamic auth (`buildHighspeedTurnExecution`).
pub fn build_turn_execution(card: &CardSnapshot, auth: &InferenceAuth, session_selection: &Value) -> ServiceResult<Value> {
    let provider_id = resolve_highspeed_provider_id(&auth.family)?;
    let reasoning = session_selection
        .get("options")
        .and_then(|o| o.get("reasoningLevel"))
        .and_then(Value::as_str);
    let mut model_selection = json!({"providerId": provider_id, "modelId": card.model});
    if let Some(r) = reasoning {
        model_selection["options"] = json!({"reasoningLevel": r});
    }
    let mut headers = build_coding_plan_auth_headers(auth)?;
    headers.push(("X-Highspeed-Card-ID".to_string(), card.card_id.clone()));
    let headers: Map<String, Value> = headers.into_iter().map(|(k, v)| (k, Value::String(v))).collect();
    Ok(json!({
        "modelSelection": model_selection,
        "requestAuth": { "apiKey": auth.zcode_jwt, "headers": headers },
        "selectionFallback": {
            "providerId": provider_id,
            "rules": [
                { "reason": "highspeed_card_expired", "providerErrorCode": HIGHSPEED_CARD_EXPIRED_PROVIDER_ERROR_CODE },
                { "reason": "highspeed_request_failed" },
            ],
            "target": session_selection,
        },
    }))
}

// ---------- response schema validation (highspeedDrawResponseSchema & friends) ----------

fn req_str(obj: &Map<String, Value>, key: &str) -> ServiceResult<String> {
    match obj.get(key) {
        Some(Value::String(s)) if !s.is_empty() => Ok(s.clone()),
        _ => inv(format!("highspeed response field {key} must be a non-empty string")),
    }
}
fn req_int(obj: &Map<String, Value>, key: &str) -> ServiceResult<i64> {
    match obj.get(key) {
        Some(Value::Number(n)) => n
            .as_i64()
            .or_else(|| n.as_f64().filter(|f| f.fract() == 0.0 && *f >= 0.0).map(|f| f as i64))
            .filter(|n| *n >= 0)
            .ok_or_else(|| ServiceError::Invalid(format!("highspeed response field {key} must be a non-negative integer"))),
        _ => inv(format!("highspeed response field {key} must be a non-negative integer")),
    }
}
fn business_code(payload: &Value) -> Option<i64> {
    payload.get("code").and_then(Value::as_i64)
}
fn parse_card(v: &Value) -> ServiceResult<Option<CardSnapshot>> {
    if v.is_null() {
        return Ok(None);
    }
    let o = v.as_object().ok_or_else(|| ServiceError::Invalid("card must be an object".into()))?;
    Ok(Some(CardSnapshot {
        card_id: req_str(o, "card_id")?,
        task_id: req_str(o, "task_id")?,
        provider: req_str(o, "provider")?,
        model: req_str(o, "model")?,
        issued_at: req_int(o, "issued_at")?,
        expires_at: req_int(o, "expires_at")?,
    }))
}
fn parse_draw_response(payload: &Value) -> ServiceResult<(Option<CardSnapshot>, i64)> {
    let o = payload.as_object().ok_or_else(|| ServiceError::Invalid("draw response must be an object".into()))?;
    if o.get("code").and_then(Value::as_i64).is_none() {
        return inv("draw response code must be an integer");
    }
    if !o.get("msg").map(Value::is_string).unwrap_or(false) {
        return inv("draw response msg must be a string");
    }
    let data = o.get("data").and_then(Value::as_object).ok_or_else(|| ServiceError::Invalid("draw response data must be an object".into()))?;
    let card = parse_card(data.get("card").unwrap_or(&Value::Null))?;
    let next_draw_at = req_int(data, "next_draw_at")?;
    Ok((card, next_draw_at))
}
fn parse_healthy_response(payload: &Value) -> ServiceResult<Value> {
    let o = payload.as_object().ok_or_else(|| ServiceError::Invalid("healthy response must be an object".into()))?;
    let data = o.get("data").and_then(Value::as_object).ok_or_else(|| ServiceError::Invalid("healthy response data must be an object".into()))?;
    Ok(json!({
        "cardId": req_str(data, "card_id")?,
        "promptTokens": req_int(data, "prompt_tokens")?,
        "completionTokens": req_int(data, "completion_tokens")?,
        "durationSeconds": req_int(data, "duration_seconds")?,
    }))
}

// ---------- transport ----------

pub trait HighspeedTransport: Send + Sync {
    fn draw(&self, task_id: &str, provider: &str, model: &str) -> ServiceResult<Value>;
    fn healthy(&self, card_id: &str) -> ServiceResult<Value>;
}

fn encode_uri_component(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub type HeaderResolver = Box<dyn Fn() -> ServiceResult<Vec<(String, String)>> + Send + Sync>;

pub struct HttpTransport {
    http: Arc<dyn HttpClient>,
    draw_url: String,
    healthy_base_url: String,
    draw_headers: HeaderResolver,
    healthy_headers: HeaderResolver,
    timeout_ms: u64,
}
impl HttpTransport {
    pub fn new(
        http: Arc<dyn HttpClient>,
        draw_url: String,
        healthy_base_url: String,
        draw_headers: HeaderResolver,
        healthy_headers: HeaderResolver,
    ) -> Self {
        Self { http, draw_url, healthy_base_url, draw_headers, healthy_headers, timeout_ms: HIGHSPEED_REQUEST_TIMEOUT_MS }
    }
}
impl std::fmt::Debug for HttpTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpTransport").field("draw_url", &self.draw_url).finish()
    }
}
impl HighspeedTransport for HttpTransport {
    fn draw(&self, task_id: &str, provider: &str, model: &str) -> ServiceResult<Value> {
        let mut headers = self
            .draw_headers
            .as_ref()()
            .map_err(|e| ServiceError::Network(format!("highspeed draw header resolution failed: {e}")))?;
        headers.push(("content-type".into(), "application/json".into()));
        let body = json!({"task_id": task_id, "provider": provider, "model": model}).to_string();
        let res = self
            .http
            .send(HttpRequest { method: "POST", url: self.draw_url.clone(), headers, body: Some(body), timeout_ms: self.timeout_ms })
            .map_err(|e| ServiceError::Network(format!("highspeed draw network error: {e}")))?;
        if !(200..300).contains(&res.status) {
            return net(format!("highspeed draw failed: {}", res.status));
        }
        let payload: Value = serde_json::from_str(&res.body)?;
        parse_draw_response(&payload)?;
        if let Some(code) = business_code(&payload) {
            if code != 0 {
                return net(format!("highspeed draw failed: business code {code}"));
            }
        }
        Ok(payload)
    }
    fn healthy(&self, card_id: &str) -> ServiceResult<Value> {
        let headers = self
            .healthy_headers
            .as_ref()()
            .map_err(|e| ServiceError::Network(format!("highspeed healthy header resolution failed: {e}")))?;
        let url = format!("{}{}/healthy", self.healthy_base_url, encode_uri_component(card_id));
        let res = self
            .http
            .send(HttpRequest { method: "GET", url, headers, body: None, timeout_ms: self.timeout_ms })
            .map_err(|e| ServiceError::Network(format!("highspeed healthy network error: {e}")))?;
        if !(200..300).contains(&res.status) {
            return net(format!("highspeed healthy failed: {}", res.status));
        }
        let payload: Value = serde_json::from_str(&res.body)?;
        let parsed = parse_healthy_response(&payload)?;
        if let Some(code) = business_code(&payload) {
            if code != 0 {
                return net(format!("highspeed healthy failed: business code {code}"));
            }
        }
        Ok(parsed)
    }
}

/// `createHighspeedMockTransport`: scenario-driven local transport.
pub struct MockTransport {
    scenario: String,
    now: Box<dyn Fn() -> i64 + Send + Sync>,
}
impl MockTransport {
    pub fn new(scenario: &str) -> Self {
        Self { scenario: scenario.to_string(), now: Box::new(now_ms) }
    }
    pub fn with_clock(mut self, now: Box<dyn Fn() -> i64 + Send + Sync>) -> Self {
        self.now = now;
        self
    }
}
impl HighspeedTransport for MockTransport {
    fn draw(&self, task_id: &str, provider: &str, model: &str) -> ServiceResult<Value> {
        if self.scenario == "hit-after-timeout" {
            std::thread::sleep(Duration::from_millis(1200));
        } else {
            std::thread::sleep(Duration::from_millis(80));
        }
        let current = (self.now)();
        if self.scenario == "miss" {
            return Ok(json!({"code": 0, "msg": "success", "data": {"card": Value::Null, "next_draw_at": current + MOCK_DRAW_COOLDOWN_MS}}));
        }
        let card_task = if self.scenario == "existing-foreign-task-card" { "mock-foreign-task" } else { task_id };
        let expires = if self.scenario == "expired-card" { current - 1 } else { current + MOCK_CARD_LIFETIME_MS };
        let card_model = if self.scenario == "hit-invalid-model" { "E2E-HIGHSPEED-MODEL-NOT-IN-REGISTRY" } else { model };
        Ok(json!({"code": 0, "msg": "success", "data": {"card": {
            "card_id": format!("hsc_mock_{current}"),
            "task_id": card_task,
            "provider": provider,
            "model": card_model,
            "issued_at": current,
            "expires_at": expires,
        }, "next_draw_at": current + MOCK_DRAW_COOLDOWN_MS}}))
    }
    fn healthy(&self, card_id: &str) -> ServiceResult<Value> {
        Ok(json!({"cardId": card_id, "promptTokens": 12_000, "completionTokens": 8_000, "durationSeconds": 90}))
    }
}

// ---------- service ----------

#[derive(Default)]
struct DrawSlot {
    result: Mutex<Option<ServiceResult<Value>>>,
    ready: Condvar,
}
impl DrawSlot {
    /// Clone-out wait: the settled draw stays readable for every waiter, like the shared Promise.
    fn wait_for(&self, budget: Duration) -> Option<ServiceResult<Value>> {
        let mut g = self.result.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(r) = &*g {
                return Some(clone_result(r));
            }
            if budget.is_zero() {
                return None;
            }
            let (ng, t) = self.ready.wait_timeout(g, budget).unwrap_or_else(|e| e.into_inner());
            g = ng;
            if t.timed_out() {
                return (*g).as_ref().map(clone_result);
            }
        }
    }
}
fn clone_result(r: &ServiceResult<Value>) -> ServiceResult<Value> {
    match r {
        Ok(v) => Ok(v.clone()),
        Err(e) => Err(ServiceError::Network(e.to_string())),
    }
}

#[derive(Default)]
struct State {
    card: Option<CardSnapshot>,
    next_draw_at: Option<i64>,
    in_flight: Option<Arc<DrawSlot>>,
}

#[derive(PartialEq, Clone, Copy)]
pub enum InferenceMode {
    Highspeed,
    SessionDefault,
}

pub struct HighspeedCardService {
    transport: Arc<dyn HighspeedTransport>,
    now: Box<dyn Fn() -> i64 + Send + Sync>,
    inference_mode: InferenceMode,
    resolve_inference_auth: Box<dyn Fn() -> ServiceResult<InferenceAuth> + Send + Sync>,
    resolve_coding_plan_supported: Box<dyn Fn() -> ServiceResult<bool> + Send + Sync>,
    resolve_model_covered: Box<dyn Fn(&str, &str) -> ServiceResult<bool> + Send + Sync>,
    state: Mutex<State>,
}

pub struct HighspeedOptions {
    pub transport: Arc<dyn HighspeedTransport>,
    pub now: Box<dyn Fn() -> i64 + Send + Sync>,
    pub inference_mode: InferenceMode,
    pub resolve_inference_auth: Box<dyn Fn() -> ServiceResult<InferenceAuth> + Send + Sync>,
    pub resolve_coding_plan_supported: Box<dyn Fn() -> ServiceResult<bool> + Send + Sync>,
    pub resolve_model_covered: Box<dyn Fn(&str, &str) -> ServiceResult<bool> + Send + Sync>,
}
impl Default for HighspeedOptions {
    /// TS option defaults (local-test fixture semantics): mock auth, gates open.
    fn default() -> Self {
        Self {
            transport: Arc::new(MockTransport::new("hit-fast")),
            now: Box::new(now_ms),
            inference_mode: InferenceMode::Highspeed,
            resolve_inference_auth: Box::new(|| {
                Ok(InferenceAuth {
                    zcode_jwt: "mock-zcode-jwt".into(),
                    family: "zai".into(),
                    coding_plan_authorization: "mock-coding-plan-jwt".into(),
                    target_type: "PERSONAL".into(),
                    organization_id: None,
                    project_id: None,
                })
            }),
            resolve_coding_plan_supported: Box::new(|| Ok(true)),
            resolve_model_covered: Box::new(|_, _| Ok(true)),
        }
    }
}

impl HighspeedCardService {
    pub fn new(o: HighspeedOptions) -> Self {
        Self {
            transport: o.transport,
            now: o.now,
            inference_mode: o.inference_mode,
            resolve_inference_auth: o.resolve_inference_auth,
            resolve_coding_plan_supported: o.resolve_coding_plan_supported,
            resolve_model_covered: o.resolve_model_covered,
            state: Mutex::new(State::default()),
        }
    }

    pub fn call(&self, method: &str, a: &[Value]) -> ServiceResult<Value> {
        match method {
            "prepareTurn" => {
                let p = a.first().and_then(Value::as_object).ok_or_else(|| ServiceError::Invalid("prepareTurn params must be an object".into()))?;
                self.prepare_turn(p)
            }
            "getSnapshot" => self.snapshot(),
            "invalidateCard" => {
                let id = a.first().and_then(Value::as_str).ok_or_else(|| ServiceError::Invalid("cardId must be a string".into()))?;
                Ok(Value::Bool(self.invalidate_card(id)))
            }
            "healthy" => {
                let id = a.first().and_then(Value::as_str).ok_or_else(|| ServiceError::Invalid("cardId must be a string".into()))?;
                self.transport.healthy(id)
            }
            _ => Err(ServiceError::UnknownMethod(format!("highspeed-card.{method}"))),
        }
    }

    fn text(p: &Map<String, Value>, key: &str) -> ServiceResult<String> {
        match p.get(key) {
            Some(Value::String(s)) if !js_trim(s).is_empty() => Ok(s.clone()),
            _ => inv(format!("{key} must be a non-empty string")),
        }
    }

    fn prepare_turn(&self, p: &Map<String, Value>) -> ServiceResult<Value> {
        let task_id = Self::text(p, "taskId")?;
        let provider_id = Self::text(p, "providerId")?;
        let model = Self::text(p, "model")?;
        let reasoning_level = p.get("reasoningLevel").and_then(Value::as_str).map(str::to_string);
        let wait_budget = match p.get("waitBudgetMs") {
            None | Some(Value::Null) => DEFAULT_WAIT_BUDGET_MS,
            Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(DEFAULT_WAIT_BUDGET_MS),
            _ => return inv("waitBudgetMs must be a number"),
        };
        let automation = p.get("automationId").and_then(Value::as_str).map(js_trim).unwrap_or("");
        let next = self.state.lock().unwrap_or_else(|e| e.into_inner()).next_draw_at;
        // Gate only on this turn's automationId, never the sticky task one.
        if !automation.is_empty() {
            return Ok(json!({"kind": "fallback", "reason": "automation", "nextDrawAt": next}));
        }
        let started = (self.now)();
        let deadline = started + wait_budget;
        self.expire_card(started);
        // NB: bind before the branch; a lock guard in the scrutinee would be held for the block.
        let current_card = self.state.lock().unwrap_or_else(|e| e.into_inner()).card.clone();
        if let Some(card) = current_card {
            return self.prepare_with_card(&card, &task_id, &provider_id, &model, reasoning_level.as_deref(), deadline);
        }
        if let Some(nd) = next {
            if started < nd {
                return Ok(json!({"kind": "fallback", "reason": "cooldown", "nextDrawAt": nd}));
            }
        }
        let Some(draw_provider) = resolve_draw_provider_id(&provider_id) else {
            return Ok(json!({"kind": "fallback", "reason": "unavailable", "nextDrawAt": next}));
        };
        let in_flight = self.state.lock().unwrap_or_else(|e| e.into_inner()).in_flight.clone();
        if in_flight.is_none() {
            // Gates only block a new draw; a budget overrun degrades as not-ready (rule 14).
            if (self.now)() >= deadline {
                return Ok(json!({"kind": "fallback", "reason": "unavailable", "nextDrawAt": next}));
            }
            if !self.is_model_covered(&provider_id, &model) {
                return Ok(json!({"kind": "fallback", "reason": "unavailable", "nextDrawAt": next}));
            }
            if (self.now)() >= deadline {
                return Ok(json!({"kind": "fallback", "reason": "unavailable", "nextDrawAt": next}));
            }
            if !self.is_coding_plan_supported() {
                return Ok(json!({"kind": "fallback", "reason": "no-coding-plan", "nextDrawAt": next}));
            }
        }
        let slot = in_flight.unwrap_or_else(|| self.start_draw(task_id.clone(), draw_provider.to_string(), model.clone()));
        let remaining = (deadline - (self.now)()).max(0) as u64;
        let outcome = slot.wait_for(Duration::from_millis(remaining));
        let Some(outcome) = outcome else {
            return Ok(json!({"kind": "fallback", "reason": "draw-timeout", "nextDrawAt": next}));
        };
        // The settled draw is consumed and released; late waiters re-read it via state.
        {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if st.in_flight.as_ref().map(|s| Arc::ptr_eq(s, &slot)).unwrap_or(false) {
                st.in_flight = None;
            }
        }
        let response = outcome?;
        self.apply_draw_response(&response)?;
        let (card, next) = {
            let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            (st.card.clone(), st.next_draw_at)
        };
        let Some(card) = card else {
            return Ok(json!({"kind": "fallback", "reason": "draw-miss", "nextDrawAt": next}));
        };
        self.prepare_with_card(&card, &task_id, &provider_id, &model, reasoning_level.as_deref(), deadline)
    }

    fn prepare_with_card(
        &self,
        card: &CardSnapshot,
        task_id: &str,
        provider_id: &str,
        model: &str,
        reasoning_level: Option<&str>,
        deadline: i64,
    ) -> ServiceResult<Value> {
        let next = self.state.lock().unwrap_or_else(|e| e.into_inner()).next_draw_at;
        if card.task_id != task_id {
            return Ok(json!({"kind": "fallback", "reason": "foreign-card", "card": card.to_json(), "nextDrawAt": next}));
        }
        if self.inference_mode == InferenceMode::SessionDefault {
            return Ok(json!({"kind": "accelerated", "card": card.to_json(), "nextDrawAt": next.unwrap_or(card.expires_at)}));
        }
        // Auth resolution shares the send budget; a sync resolver cannot be raced, so an already
        // spent budget degrades exactly like the TS race losing.
        if (self.now)() >= deadline {
            return Ok(json!({"kind": "fallback", "reason": "draw-timeout", "card": card.to_json(), "nextDrawAt": next}));
        }
        let auth = (self.resolve_inference_auth)()?;
        if (self.now)() >= deadline {
            return Ok(json!({"kind": "fallback", "reason": "draw-timeout", "card": card.to_json(), "nextDrawAt": next}));
        }
        // The fallback target is this submission's session selection (provider/model/level),
        // independent of the card and of any CLI runtime state.
        let mut session_selection = json!({"providerId": provider_id, "modelId": model});
        if let Some(r) = reasoning_level {
            session_selection["options"] = json!({"reasoningLevel": r});
        }
        let execution = build_turn_execution(card, &auth, &session_selection)?;
        Ok(json!({"kind": "accelerated", "card": card.to_json(), "nextDrawAt": next.unwrap_or(card.expires_at), "execution": execution}))
    }

    fn snapshot(&self) -> ServiceResult<Value> {
        self.expire_card((self.now)());
        let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        Ok(json!({
            "card": st.card.as_ref().map(CardSnapshot::to_json).unwrap_or(Value::Null),
            "nextDrawAt": st.next_draw_at,
            "drawing": st.in_flight.is_some(),
        }))
    }

    fn invalidate_card(&self, card_id: &str) -> bool {
        self.expire_card((self.now)());
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.card.as_ref().map(|c| c.card_id.as_str()) != Some(card_id) {
            return false;
        }
        st.card = None;
        true
    }

    fn is_coding_plan_supported(&self) -> bool {
        (self.resolve_coding_plan_supported)().unwrap_or(false)
    }
    fn is_model_covered(&self, provider_id: &str, model: &str) -> bool {
        (self.resolve_model_covered)(provider_id, model).unwrap_or(false)
    }

    fn start_draw(&self, task_id: String, provider: String, model: String) -> Arc<DrawSlot> {
        let slot = Arc::new(DrawSlot::default());
        self.state.lock().unwrap_or_else(|e| e.into_inner()).in_flight = Some(slot.clone());
        let thread_slot = slot.clone();
        let transport = self.transport.clone();
        std::thread::spawn(move || {
            let r = transport.draw(&task_id, &provider, &model);
            *thread_slot.result.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
            thread_slot.ready.notify_all();
        });
        slot
    }

    fn apply_draw_response(&self, response: &Value) -> ServiceResult<()> {
        let (card, next_draw_at) = parse_draw_response(response)?;
        let now = (self.now)();
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.next_draw_at = Some(next_draw_at);
        st.card = card.filter(|c| c.expires_at > now);
        Ok(())
    }

    fn expire_card(&self, now: i64) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.card.as_ref().map(|c| c.expires_at <= now).unwrap_or(false) {
            st.card = None;
        }
    }
}
