//! App-side glue for workflow actors (feature `run-host`): [`EngineActorTurns`] implements
//! `reev_workflow::actor_driver::ActorTurns` over the agent core's `create_session_ex` / `run_actor_turn` / `stop`,
//! and [`ActorToolPorts`] adapts the process-wide [`ActorRegistry`] to the tools crate's workflow-control ports.
//!
//! Wiring (the integrator's side):
//! ```ignore
//! let registry = ActorRegistry::new();
//! let turns = Arc::new(EngineActorTurns::new(engine.clone(), parent_info));
//! // per run, in HostConfig.driver_factory:
//! //   let ports = ActorPorts::new(link.clone(), record_fn, registry.clone());
//! //   Box::new(ActorDriver::new(link.clone(), turns.clone(), world.clone(), ports))
//! let ctl = Arc::new(ActorToolPorts::new(registry));
//! tools.with_workflow_control(ctl.clone() /*submit*/, ctl.clone() /*escalate*/, ctl /*run*/);
//! ```
use crate::ports::{DynamicWorkflowRunPort, EscalateOutcome, ResolveQuestionResult, SubmitVerdict, WorkflowEscalatePort, WorkflowSubmitPort};
use reev_agent_core::engine::actor::{ActorTurn, ActorTurnEnd};
use reev_agent_core::types::Mode;
use reev_agent_core::Engine;
use reev_workflow::actor_driver::{ActorRegistry, ActorTurns, TurnEnd, TurnOutcome, TurnRequest};
use reev_workflow::errors::{ErrorCode, WorkflowError};
use reev_workflow::ports::{EscalateOutcome as WfEscalate, PortSubmitVerdict, ResolveOutcome};
use reev_workflow::types::{AskStats, Persona};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// What a child session inherits from the run's parent session.
#[derive(Debug, Clone)]
pub struct ParentInfo {
    pub cwd: String,
    pub model: Option<String>,
    pub model_selection: Option<Value>,
    pub workspace: Option<Value>,
    pub mode: Mode,
    pub thought_level: Option<String>,
}

pub type ParentInfoFn = Arc<dyn Fn(&str) -> Option<ParentInfo> + Send + Sync>;

pub struct EngineActorTurns {
    engine: Engine,
    parent_info: ParentInfoFn,
    cancels: Mutex<HashMap<String, reev_agent_core::types::Cancel>>,
}

impl EngineActorTurns {
    pub fn new(engine: Engine, parent_info: ParentInfoFn) -> Self {
        Self { engine, parent_info, cancels: Mutex::new(HashMap::new()) }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Provider failures a retry cannot fix (bad key, no quota, unknown model): they stop the run instead of failing one ask.
/// HEURISTIC over the turn's error text: the core records only the message on a failed turn.
pub fn is_permanent_provider_error(message: &str) -> bool {
    let m = message.to_ascii_lowercase();
    ["401", "403", "unauthorized", "authentication", "invalid api key", "invalid_api_key", "permission denied", "quota", "insufficient_quota", "billing", "credit balance", "model not found", "model_not_found"].iter().any(|k| m.contains(k))
}

/// `ActorTurn` -> the driver's `TurnOutcome` (pure; per-turn increments pass through).
pub fn map_turn(t: ActorTurn) -> TurnOutcome {
    let stats = AskStats { tokens: t.stats.tokens, tool_calls: t.stats.tool_calls, turns: t.stats.turns, world_tool_calls: None };
    let end = match t.ended {
        ActorTurnEnd::Completed => TurnEnd::Ended,
        ActorTurnEnd::Interrupted => TurnEnd::Interrupted,
        ActorTurnEnd::Error(m) if is_permanent_provider_error(&m) => TurnEnd::ProviderStop(m),
        ActorTurnEnd::Error(m) => TurnEnd::Failed(WorkflowError::new(ErrorCode::DriverError, m)),
    };
    TurnOutcome { final_text: t.final_text, stats, end }
}

impl ActorTurns for EngineActorTurns {
    fn create_child(&self, parent: &str, cwd: Option<&str>, persona: &Persona, seed: Option<&Value>) -> Result<String, String> {
        if seed.map(|s| !s.is_null()).unwrap_or(false) {
            // No engine hook seeds a session transcript yet (amend carry); fail loudly rather than drop it.
            return Err("seed transcripts are not supported by the agent core yet".into());
        }
        let info = (self.parent_info)(parent).ok_or_else(|| format!("parent session not found: {parent}"))?;
        let model = persona.model.clone().or(info.model.clone());
        // A persona model pin replaces the parent's provider selection; otherwise the child inherits it.
        let selection = if persona.model.is_some() { None } else { info.model_selection.clone() };
        let title = persona.name.clone().unwrap_or_else(|| "workflow actor".to_string());
        let v = self
            .engine
            .create_session_ex(cwd.unwrap_or(&info.cwd), model, selection, info.workspace.clone(), Some(info.mode), info.thought_level.clone(), Some(title), None, Some(parent.to_string()))
            .map_err(|e| e.message)?;
        let id = v["sessionId"].as_str().ok_or("no child session id")?.to_string();
        lock(&self.cancels).insert(id.clone(), Arc::new(std::sync::atomic::AtomicBool::new(false)));
        Ok(id)
    }

    fn run_turn(&self, req: &TurnRequest) -> TurnOutcome {
        let cancel = lock(&self.cancels).get(&req.child_session_id).cloned().unwrap_or_default();
        cancel.store(false, std::sync::atomic::Ordering::SeqCst);
        // The persona's system text rides on the first turn only (see `PersonaPreface`); later turns are untouched.
        match self.engine.run_actor_turn_cancellable(&req.child_session_id, &req.instructions, &cancel) {
            Ok(t) => map_turn(t),
            Err(e) => TurnOutcome { final_text: String::new(), stats: AskStats::default(), end: TurnEnd::Failed(WorkflowError::new(ErrorCode::DriverError, e.message)) },
        }
    }

    fn stop(&self, child_session_id: &str) {
        if let Some(c) = lock(&self.cancels).get(child_session_id) {
            c.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        let _ = self.engine.stop(child_session_id, true);
    }
}

/// Session-scoped submit/escalate/resolve ports over the process registry. The request must name the calling
/// session (`sessionId` / `session_id`, added by the tools lane's delta 29); without it the call fails closed.
pub struct ActorToolPorts {
    registry: ActorRegistry,
}

impl ActorToolPorts {
    pub fn new(registry: ActorRegistry) -> Self {
        Self { registry }
    }
}

fn session_of(request: &Value) -> Result<&str, String> {
    request
        .get("sessionId")
        .or_else(|| request.get("session_id"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "workflow control request carries no session id".to_string())
}

impl WorkflowSubmitPort for ActorToolPorts {
    fn respond(&self, request: Value) -> Result<SubmitVerdict, String> {
        let sid = session_of(&request)?.to_string();
        let payload = request.get("result").cloned().unwrap_or(Value::Null);
        Ok(match self.registry.submit_respond(&sid, &payload)? {
            PortSubmitVerdict::Accept => SubmitVerdict::Accept,
            PortSubmitVerdict::Reject(v) => SubmitVerdict::Reject(v.into_iter().map(|x| crate::contract::Violation { path: x.path, expected: x.expected, got: x.got }).collect()),
        })
    }
}

impl WorkflowEscalatePort for ActorToolPorts {
    fn escalate(&self, request: Value) -> Result<EscalateOutcome, String> {
        let sid = session_of(&request)?.to_string();
        let question = request.get("question").and_then(Value::as_str).unwrap_or_default();
        let context = request.get("context").and_then(Value::as_str);
        Ok(match self.registry.escalate(&sid, question, context)? {
            WfEscalate::Answered { answer, qid } => EscalateOutcome::Answered { answer, qid },
            WfEscalate::Refused { reason, message } => EscalateOutcome::Refused { message, reason: reason.to_string() },
        })
    }
}

impl DynamicWorkflowRunPort for ActorToolPorts {
    fn resolve_question(&self, question_id: &str, answer: &str) -> Result<ResolveQuestionResult, String> {
        Ok(match self.registry.resolve_question(question_id, answer) {
            ResolveOutcome::Resolved { qid } => ResolveQuestionResult { ok: true, qid, reason: String::new(), message: String::new() },
            ResolveOutcome::Refused { reason, message } => ResolveQuestionResult { ok: false, qid: question_id.to_string(), reason: reason.to_string(), message },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reev_agent_core::engine::actor::ActorTurnStats;

    fn turn(ended: ActorTurnEnd) -> ActorTurn {
        ActorTurn { final_text: "t".into(), stats: ActorTurnStats { tokens: 5, tool_calls: 2, turns: 1 }, ended }
    }

    #[test]
    fn turn_ends_map_onto_driver_outcomes() {
        let o = map_turn(turn(ActorTurnEnd::Completed));
        assert!(matches!(o.end, TurnEnd::Ended));
        assert_eq!((o.stats.tokens, o.stats.tool_calls, o.stats.turns, o.final_text.as_str()), (5, 2, 1, "t"));
        assert!(matches!(map_turn(turn(ActorTurnEnd::Interrupted)).end, TurnEnd::Interrupted));
        assert!(matches!(map_turn(turn(ActorTurnEnd::Error("HTTP 401 unauthorized".into()))).end, TurnEnd::ProviderStop(_)));
        match map_turn(turn(ActorTurnEnd::Error("stream reset".into()))).end {
            TurnEnd::Failed(e) => assert_eq!(e.code, ErrorCode::DriverError),
            _ => panic!("expected Failed"),
        }
    }

    #[test]
    fn ports_fail_closed_without_a_session_or_an_actor() {
        let p = ActorToolPorts::new(ActorRegistry::new());
        assert!(p.respond(serde_json::json!({"toolCallId": "c", "result": {}})).unwrap_err().contains("no session id"));
        assert!(p.respond(serde_json::json!({"sessionId": "ses_x", "result": {}})).unwrap_err().contains("not a workflow actor"));
        assert!(p.escalate(serde_json::json!({"sessionId": "ses_x", "question": "q"})).is_err());
        let r = p.resolve_question("dwfq-1", "a").unwrap();
        assert!(!r.ok);
        assert_eq!(r.reason, "run_not_in_flight");
    }
}
