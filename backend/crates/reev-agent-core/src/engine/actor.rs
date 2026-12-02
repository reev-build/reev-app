//! Workflow-actor turns: one persistent child session per actor, one blocking turn per ask.
//!
//! The subagent runner (`run_plain_subagent`) makes a new child per call and fences its result; a workflow actor is one
//! session whose history carries across asks. The host creates the session once (`create_session_ex` with the run's
//! parent session id) and then calls [`Engine::run_actor_turn`] for every ask, in the order the workflow engine's
//! per-actor FIFO starts them (never two at once on one session).
use super::*;

/// What the session recorded when its last turn finished (written before the session goes idle).
#[derive(Debug, Clone)]
pub struct LastTurn {
    pub turn_id: String,
    /// `completed` | `interrupted` | `error`.
    pub outcome: String,
    pub error: Option<String>,
    pub usage: Usage,
    pub steps: u64,
}

/// How the turn ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActorTurnEnd {
    Completed,
    /// Stopped by `cancel` / `stop` (or a stop directive); deliver nothing to the workflow engine.
    Interrupted,
    /// The model or provider failed; the text is the turn's error message.
    Error(String),
}

/// Per-turn counts (increments, not session totals): feed them to the workflow engine's `ask_stats` as they are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ActorTurnStats {
    /// Input + output tokens of this turn.
    pub tokens: u64,
    /// Tool calls the model made in this turn.
    pub tool_calls: u64,
    /// Model requests (steps) of this turn.
    pub turns: u64,
}

#[derive(Debug, Clone)]
pub struct ActorTurn {
    /// The raw text of the turn's last assistant message that has any (NOT fenced or capped): the value of an untyped ask.
    pub final_text: String,
    pub stats: ActorTurnStats,
    pub ended: ActorTurnEnd,
}

impl Engine {
    /// Run one turn on an actor's session and block until it ends. Errors (`RpcError`): unknown or closed session,
    /// empty text, or a turn already in flight on this session (an actor runs one ask at a time).
    pub fn run_actor_turn(&self, child_id: &str, text: &str) -> Result<ActorTurn, RpcError> {
        self.run_actor_turn_cancellable(child_id, text, &Arc::new(AtomicBool::new(false)))
    }

    /// As [`Engine::run_actor_turn`]; setting `cancel` stops the turn (queue cleared) and returns `Interrupted`.
    pub fn run_actor_turn_cancellable(&self, child_id: &str, text: &str, cancel: &Cancel) -> Result<ActorTurn, RpcError> {
        let s = self.get(child_id)?;
        if s.queue.lock().unwrap_or_else(|e| e.into_inner()).running {
            return Err(RpcError::new(RpcError::BUSY, "actor session already has a turn in flight"));
        }
        *s.last_turn.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let sent = self.send_item(child_id, text, None, None)?;
        let Some(turn_id) = sent["turnId"].as_str().map(str::to_string) else {
            return Err(RpcError::new(RpcError::BUSY, "actor session already has a turn in flight"));
        };
        let mut interrupted = false;
        loop {
            if self.wait_idle(child_id, Duration::from_millis(50)) {
                break;
            }
            if cancel.load(Ordering::SeqCst) && !interrupted {
                interrupted = true;
                let _ = self.stop(child_id, true);
                self.wait_idle(child_id, Duration::from_secs(5));
                break;
            }
        }
        let last = s.last_turn.lock().unwrap_or_else(|e| e.into_inner()).clone().filter(|l| l.turn_id == turn_id);
        let msgs = s.messages.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mine = |m: &Message| m.turn_id.as_deref() == Some(turn_id.as_str());
        let final_text = msgs.iter().rev().filter(|m| m.role == Role::Assistant && mine(m)).map(|m| m.text()).find(|t| !t.trim().is_empty()).unwrap_or_default();
        let tool_calls = msgs.iter().filter(|m| m.role == Role::Assistant && mine(m)).flat_map(|m| m.parts.iter()).filter(|p| matches!(p, Part::ToolCall { .. })).count() as u64;
        let (tokens, steps) = last.as_ref().map(|l| (l.usage.input_tokens + l.usage.output_tokens, l.steps)).unwrap_or((0, 0));
        let ended = match (&last, interrupted) {
            (_, true) => ActorTurnEnd::Interrupted,
            (Some(l), _) if l.outcome == "completed" => ActorTurnEnd::Completed,
            (Some(l), _) if l.outcome == "interrupted" => ActorTurnEnd::Interrupted,
            (Some(l), _) => ActorTurnEnd::Error(l.error.clone().unwrap_or_else(|| "turn failed".into())),
            (None, _) => ActorTurnEnd::Error("turn did not finish".into()),
        };
        Ok(ActorTurn { final_text, stats: ActorTurnStats { tokens, tool_calls, turns: steps }, ended })
    }
}
