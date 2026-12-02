//! Channel `agent-control`: thin wire for engine RPCs the client had no route to (`host/agent-control/<command>`).
//! Each command forwards its params unchanged to one engine method through the session backend:
//!
//! | command | engine method | params |
//! | retryStronger | session/retryStronger | {sessionId, target?} -> {turnId, tier} or error alreadyTopTier |
//! | nextTier | session/nextTier | {sessionId, target?} -> {alreadyTopTier, tier, current} (read-only) |
//! | subagentLimits | subagent/limits | {} |
//! | subagentSetLimits | subagent/setLimits | {maxConcurrent?, ...} (engine clamps 1..16) |
//! | subagentCancel | subagent/cancel | {childSessionId} |
//! | subagentStopAll | subagent/stopAll | {sessionId} |
//! | breakerState | breaker/state | {sessionId} |
//! | breakerSignoff | breaker/signoff | {sessionId} |
//! | memoryPending | memory/pending | {sessionId?} |
//! | memoryApprove | memory/approve | {proposalId, text?} |
//! | memoryReject | memory/reject | {proposalId} |
//! | memoryUndo | memory/undo | {proposalId} |
use super::{invalid, svc_err, Service, SessionBackend, SvcResult};
use serde_json::Value;
use std::sync::Arc;

pub const CHANNEL: &str = "agent-control";

const MAP: &[(&str, &str)] = &[
    ("retryStronger", "session/retryStronger"),
    ("nextTier", "session/nextTier"),
    ("subagentLimits", "subagent/limits"),
    ("subagentSetLimits", "subagent/setLimits"),
    ("subagentCancel", "subagent/cancel"),
    ("subagentStopAll", "subagent/stopAll"),
    ("breakerState", "breaker/state"),
    ("breakerSignoff", "breaker/signoff"),
    ("memoryPending", "memory/pending"),
    ("memoryApprove", "memory/approve"),
    ("memoryReject", "memory/reject"),
    ("memoryUndo", "memory/undo"),
];

pub struct AgentControlService {
    backend: Arc<dyn SessionBackend>,
}

impl AgentControlService {
    pub fn new(backend: Arc<dyn SessionBackend>) -> Self {
        Self { backend }
    }
}

impl Service for AgentControlService {
    fn channel(&self) -> &'static str {
        CHANNEL
    }
    fn commands(&self) -> &'static [&'static str] {
        &["retryStronger", "nextTier", "subagentLimits", "subagentSetLimits", "subagentCancel", "subagentStopAll", "breakerState", "breakerSignoff", "memoryPending", "memoryApprove", "memoryReject", "memoryUndo"]
    }
    fn call(&self, command: &str, params: Value) -> SvcResult {
        let Some((_, method)) = MAP.iter().find(|(c, _)| *c == command) else {
            return Err(svc_err("fault.service.unknownCommand", &format!("{CHANNEL}/{command}")));
        };
        if !params.is_object() && !params.is_null() {
            return Err(invalid("params"));
        }
        self.backend.forward(method, if params.is_null() { serde_json::json!({}) } else { params })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Rec(Mutex<Vec<(String, Value)>>);
    impl SessionBackend for Rec {
        fn forward(&self, m: &str, p: Value) -> SvcResult {
            self.0.lock().unwrap().push((m.to_string(), p));
            Ok(json!({"ok": true}))
        }
    }

    #[test]
    fn every_command_forwards_to_its_engine_method() {
        let r = Arc::new(Rec::default());
        let s = AgentControlService::new(r.clone());
        assert_eq!(s.commands().len(), MAP.len());
        for (c, m) in MAP {
            s.call(c, json!({"sessionId": "s", "maxConcurrent": 4})).unwrap();
            let (got, p) = r.0.lock().unwrap().last().unwrap().clone();
            assert_eq!(&got, m);
            assert_eq!(p["maxConcurrent"], 4);
        }
        s.call("subagentLimits", Value::Null).unwrap();
        assert_eq!(r.0.lock().unwrap().last().unwrap().1, json!({}));
        assert!(s.call("nope", json!({})).is_err());
        assert!(s.call("breakerState", json!("x")).is_err());
    }
}
