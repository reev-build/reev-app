//! Small host channels: prompt-attachment-transfer (local), client-scenes, broadcast (single window, no parentPort).
use crate::oauth_providers::{http_json, zcode_origin, HttpClient, HttpRequest};
use crate::{ServiceError, ServiceResult};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Event push: `(channel, event, data)`.
pub type Emit<'a> = &'a dyn Fn(&str, &str, Value);

fn obj(a: &[Value], i: usize) -> ServiceResult<&serde_json::Map<String, Value>> {
    a.get(i).and_then(Value::as_object).ok_or_else(|| ServiceError::Invalid(format!("argument {i} must be an object")))
}
fn s(a: &[Value], i: usize) -> ServiceResult<&str> {
    a.get(i).and_then(Value::as_str).ok_or_else(|| ServiceError::Invalid(format!("argument {i} must be a string")))
}

// ---- prompt-attachment-transfer (createLocalPromptAttachmentTransferService) ----
pub struct PromptAttachmentTransfer;
impl PromptAttachmentTransfer {
    pub const COMMANDS: &'static [&'static str] = &["stage", "adopt", "cancel", "cleanup"];
    pub fn call(&self, command: &str, a: &[Value]) -> ServiceResult<Value> {
        match command {
            "stage" => {
                let p = obj(a, 0)?;
                // TS reads only operationId/sizeBytes/localPath; the rest of the descriptor is
                // pass-through metadata and must not be required (parity).
                let st = |k: &str| p.get(k).and_then(Value::as_str).ok_or_else(|| ServiceError::Invalid(format!("{k} required")));
                let (op, local) = (st("operationId")?, st("localPath")?);
                let bytes = match p.get("sizeBytes").and_then(Value::as_f64) {
                    Some(n) if n > 0.0 => n as u64,
                    _ => std::fs::metadata(local).map(|m| m.len()).unwrap_or(0),
                };
                // local workspace stays zero-copy: the ref is the local path, nothing staged
                Ok(json!({"operationId": op, "ref": local, "bytes": bytes, "staged": false}))
            }
            "adopt" | "cancel" | "cleanup" => { s(a, 0)?; Ok(Value::Null) }
            c => Err(ServiceError::UnknownMethod(format!("prompt-attachment-transfer.{c}"))),
        }
    }
}

// ---- client-scenes ----
pub struct ClientScenes { http: Arc<dyn HttpClient>, env: HashMap<String, String> }
impl ClientScenes {
    pub const COMMANDS: &'static [&'static str] = &["list"];
    pub fn new(http: Arc<dyn HttpClient>, env: HashMap<String, String>) -> Self { Self { http, env } }
    pub fn call(&self, command: &str, _a: &[Value]) -> ServiceResult<Value> {
        if command != "list" { return Err(ServiceError::UnknownMethod(format!("client-scenes.{command}"))); }
        let origin = zcode_origin(&self.env).map_err(ServiceError::Invalid)?;
        http_json(self.http.as_ref(), HttpRequest { method: "GET", url: format!("{origin}/api/v1/client/scenes"), headers: vec![], body: None, timeout_ms: 30_000 })
    }
}

// ---- broadcast (no parentPort: local claims only) ----
const CLAIM_TTL_MS: i64 = 5_000;
const CLAIM_RETRY_MS: i64 = 250;
const MAX_LOCAL_CLAIMS: usize = 1_024;

struct Claim { token: String, committed: bool, expires_at: Option<i64> }

pub struct Broadcast {
    claims: Mutex<Vec<(String, Claim)>>, // insertion ordered (Map semantics)
    now: Box<dyn Fn() -> i64 + Send + Sync>,
    seq: std::sync::atomic::AtomicU64,
}
impl Default for Broadcast {
    fn default() -> Self {
        Self { claims: Mutex::new(vec![]), seq: Default::default(), now: Box::new(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)) }
    }
}
impl Broadcast {
    pub const COMMANDS: &'static [&'static str] = &["send", "acquireClaim", "commitClaim", "releaseClaim", "tryClaim"];
    pub fn with_clock(mut self, now: Box<dyn Fn() -> i64 + Send + Sync>) -> Self { self.now = now; self }

    fn prune(claims: &mut Vec<(String, Claim)>, now: i64) {
        claims.retain(|(_, c)| c.committed || c.expires_at.map(|e| e > now).unwrap_or(true));
        while claims.len() > MAX_LOCAL_CLAIMS { claims.remove(0); }
    }
    fn token(&self) -> String {
        use rand::Rng;
        let n = self.seq.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        format!("local-{:032x}-{n}", rand::thread_rng().gen::<u128>())
    }
    fn acquire(&self, key: &str) -> Value {
        let key = key.trim();
        if key.is_empty() { return json!({"status": "unavailable"}); }
        let now = (self.now)();
        let mut c = self.claims.lock().unwrap_or_else(|e| e.into_inner());
        Self::prune(&mut c, now);
        if let Some((_, ex)) = c.iter().find(|(k, _)| k == key) {
            if ex.committed { return json!({"status": "committed"}); }
            return json!({"status": "busy", "retryAfterMs": (ex.expires_at.unwrap_or(now) - now).clamp(0, CLAIM_RETRY_MS)});
        }
        let token = self.token();
        c.push((key.to_string(), Claim { token: token.clone(), committed: false, expires_at: Some(now + CLAIM_TTL_MS) }));
        Self::prune(&mut c, now);
        json!({"status": "acquired", "lease": {"key": key, "token": token}})
    }
    fn lease(a: &[Value]) -> ServiceResult<(String, String)> {
        let l = obj(a, 0)?;
        let g = |k: &str| l.get(k).and_then(Value::as_str).map(String::from).ok_or_else(|| ServiceError::Invalid(format!("lease.{k} required")));
        Ok((g("key")?, g("token")?))
    }
    pub fn call(&self, command: &str, a: &[Value], emit: Emit) -> ServiceResult<Value> {
        match command {
            "send" => {
                let m = obj(a, 0)?;
                if m.get("channel").and_then(Value::as_str).map(str::is_empty).unwrap_or(true) { return Err(ServiceError::Invalid("channel required".into())); }
                if let Some(w) = m.get("sourceWindowId") { if !(w.is_i64() || w.is_u64()) { return Err(ServiceError::Invalid("sourceWindowId must be an integer".into())); } }
                emit("broadcast", "onMessage", Value::Object(m.clone()));
                Ok(Value::Null)
            }
            "acquireClaim" => Ok(self.acquire(s(a, 0)?)),
            "commitClaim" | "releaseClaim" => {
                let (key, token) = Self::lease(a)?;
                let now = (self.now)();
                let mut c = self.claims.lock().unwrap_or_else(|e| e.into_inner());
                Self::prune(&mut c, now);
                if let Some(i) = c.iter().position(|(k, cl)| *k == key && !cl.committed && cl.token == token) {
                    if command == "commitClaim" { c[i].1.committed = true; c[i].1.expires_at = None; } else { c.remove(i); }
                }
                Ok(Value::Null)
            }
            "tryClaim" => {
                let r = self.acquire(s(a, 0)?);
                if r["status"] != "acquired" { return Ok(json!(false)); }
                let lease = r["lease"].clone();
                self.call("commitClaim", &[lease], emit)?;
                Ok(json!(true))
            }
            c => Err(ServiceError::UnknownMethod(format!("broadcast.{c}"))),
        }
    }
}
