//! Host-facing bridges implementing the three workflow ports the tools crate exposes
//! (`WorkflowSubmitPort`, `WorkflowEscalatePort`, `DynamicWorkflowRunPort`) on top of the
//! engine, ported from bootstrap/src/app/workflow-driver-submit-bridge.ts,
//! workflow-driver-escalation.ts and workflow-escalation-registry.ts.
//!
//! Pure memory, no I/O and no async runtime: answers cross threads through parked slots
//! (Mutex + Condvar); journaling/emit stays host-side through the `record` closures, in the
//! same call order as the reference (park -> record, withdraw on record failure).

use crate::engine::Engine;
use crate::errors::Violation;
use crate::types::{InstanceRef, SubmitVerdict};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex};

/// Per-ask escalation budget (workflow-driver-helpers.ts `MAX_ESCALATIONS_PER_ASK`).
pub const MAX_ESCALATIONS_PER_ASK: u32 = 3;

/// Verbatim budget-exhausted tool-result wording (a normal result, not an error).
pub const ESCALATION_BUDGET_EXHAUSTED: &str = "Escalation budget exhausted: at most 3 escalations per task. Do not call escalate again. Proceed on your best judgement with the information you have, and state in your final result the assumptions you relied on and the doubts that remain.";

/// Verbatim no-active-ask refusal wording (makeSessionEscalatePort).
pub const ESCALATION_NO_ACTIVE_ASK: &str = "No ask is in flight, so there is nowhere to park this question and nobody would answer it. Escalate only while working on an ask.";

/// Retired qid memory cap (`RETIRED_HISTORY_LIMIT`): a long-lived session can Q&A arbitrarily
/// often; an unbounded history table is a silent memory leak. Evicted ids degrade to
/// `unknown_question`, which is honest.
const RETIRED_HISTORY_LIMIT: usize = 256;

/// Fold any string into `[A-Za-z0-9.\-_]`: literal `_` escapes to `__` FIRST, then every char
/// outside `[A-Za-z0-9.-]` maps to a single `_`. The order is the contract (reversing it breaks
/// the escape). Output is pure ASCII, so byte slicing equals the reference's UTF-16 slicing.
pub fn sanitize_id_segment(value: &str) -> String {
    let escaped = value.replace('_', "__");
    escaped.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect()
}

/// qid fragment candidates, short to long, ending in the full sanitized runId body
/// (`questionIdFragments`). The `dwfrun-` prefix is stripped: identical on every run, it only
/// lengthens ids. Dedup so short runIds don't re-check the same candidate.
pub fn question_id_fragments(run_id: &str) -> Vec<String> {
    let body = run_id.strip_prefix("dwfrun-").unwrap_or(run_id);
    let full = sanitize_id_segment(body);
    let mut out: Vec<String> = Vec::new();
    for cand in [&full[..full.len().min(8)], &full[..full.len().min(16)], full.as_str()] {
        let c = cand.to_string();
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// A parked answer slot: the tool-call thread blocks in `take` until `fill` delivers.
struct Slot<T> {
    state: Mutex<Option<T>>,
    cv: Condvar,
}

impl<T> Slot<T> {
    fn new() -> Arc<Self> {
        Arc::new(Self { state: Mutex::new(None), cv: Condvar::new() })
    }
    fn fill(&self, v: T) {
        *self.state.lock().unwrap() = Some(v);
        self.cv.notify_all();
    }
    fn take(&self) -> T {
        let mut g = self.state.lock().unwrap();
        loop {
            if let Some(v) = g.take() {
                return v;
            }
            g = self.cv.wait(g).unwrap();
        }
    }
}

// ---------------------------------------------------------------------------
// EscalationRegistry (workflow-escalation-registry.ts): the single wiring between the
// driver (parks questions) and the run service (answers them). Memory-only BY DESIGN: a
// persisted pending table would outlive the parked callers and lie after a restart.
// ---------------------------------------------------------------------------

/// Facts needed to park a question (the qid is already minted by the caller).
#[derive(Debug, Clone, PartialEq)]
pub struct ParkedQuestionInput {
    pub qid: String,
    pub run_id: String,
    /// The asking actor in `refToString` form (e.g. `actor#1@1`).
    pub actor: String,
    /// The actor's effective name (`agent("poet")` -> "poet"); absent for anonymous actors.
    pub actor_name: Option<String>,
    pub question: String,
    pub context: Option<String>,
    /// Epoch ms, read once by the caller and shared by the event and the parked record.
    pub asked_at: i64,
}

struct Parked {
    input: ParkedQuestionInput,
    settle: Box<dyn Fn(String) + Send>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RetiredReason {
    Resolved,
    Withdrawn,
}

/// Run-service answer outcome (TS `DynamicWorkflowResolveQuestionResult`); refusal messages are
/// verbatim from the registry, each stating the current fact and the next step.
#[derive(Debug, Clone, PartialEq)]
pub enum ResolveOutcome {
    Resolved { qid: String },
    Refused { reason: &'static str, message: String },
}

#[derive(Default)]
pub struct EscalationRegistry {
    /// Insertion order IS question order (`pending_for` depends on it).
    parked: Mutex<Vec<Parked>>,
    retired: Mutex<VecDeque<(String, RetiredReason)>>,
}

impl EscalationRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// The caller must have checked `is_taken` first (the mint loop does): re-parking an id
    /// would silently replace the earlier waiter, which is how answers get misrouted.
    pub fn park(&self, input: ParkedQuestionInput, settle: impl Fn(String) + Send + 'static) {
        self.parked.lock().unwrap().push(Parked { input, settle: Box::new(settle) });
    }

    pub fn is_taken(&self, qid: &str) -> bool {
        self.parked.lock().unwrap().iter().any(|p| p.input.qid == qid)
            || self.retired.lock().unwrap().iter().any(|(id, _)| id == qid)
    }

    fn retire(&self, qid: &str, reason: RetiredReason) {
        self.parked.lock().unwrap().retain(|p| p.input.qid != qid);
        let mut retired = self.retired.lock().unwrap();
        retired.push_back((qid.to_string(), reason));
        while retired.len() > RETIRED_HISTORY_LIMIT {
            retired.pop_front();
        }
    }

    /// Withdraw WITHOUT answering (ask cancelled / turn failed; the caller rejects the parked
    /// caller itself). Only meaningful for parked ids: a resolved qid must not be downgraded to
    /// `run_not_in_flight` ("answer delivered" and "nobody waiting" are different facts).
    pub fn withdraw(&self, qid: &str) {
        if !self.parked.lock().unwrap().iter().any(|p| p.input.qid == qid) {
            return;
        }
        self.retire(qid, RetiredReason::Withdrawn);
    }

    /// Settle a parked question. `settle` runs AFTER the id is retired, so any re-entrancy on
    /// the answering chain (e.g. another escalate in the same turn) already sees the id gone.
    pub fn resolve(&self, qid: &str, answer: &str) -> ResolveOutcome {
        let entry = {
            let mut parked = self.parked.lock().unwrap();
            parked.iter().position(|p| p.input.qid == qid).map(|i| parked.remove(i))
        };
        let Some(entry) = entry else {
            let reason = self.retired.lock().unwrap().iter().rev().find(|(id, _)| id == qid).map(|(_, r)| *r);
            return match reason {
                Some(RetiredReason::Resolved) => ResolveOutcome::Refused {
                    reason: "already_resolved",
                    message: format!(
                        "Question {qid} was already answered and the subagent has moved on with that answer. No need to answer again; if you have more to add, wait for its next escalation."
                    ),
                },
                Some(RetiredReason::Withdrawn) => ResolveOutcome::Refused {
                    reason: "run_not_in_flight",
                    message: format!(
                        "The ask that raised question {qid} is no longer in flight (the run was cancelled, or that ask already failed), so nobody is waiting for this answer. Use GetWorkflowRun to see the run's current state before deciding what to do next."
                    ),
                },
                None => ResolveOutcome::Refused {
                    reason: "unknown_question",
                    message: format!(
                        "Unknown question id {qid}. It may be misspelled, or it may come from a process that is gone: parked questions are not persisted, so they vanish on restart (a resume makes the subagent ask again under a new id). Use GetWorkflowRun to read the run's pendingQuestions for the ids that are actually awaiting an answer."
                    ),
                },
            };
        };
        self.retire(qid, RetiredReason::Resolved);
        (entry.settle)(answer.to_string());
        ResolveOutcome::Resolved { qid: qid.to_string() }
    }

    /// The run's currently parked questions, in asking order (the `pendingQuestions` snapshot).
    pub fn pending_for(&self, run_id: &str) -> Vec<Value> {
        self.parked
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.input.run_id == run_id)
            .map(|p| {
                let i = &p.input;
                let mut v = json!({"qid": i.qid, "actor": i.actor, "question": i.question, "askedAt": i.asked_at});
                if let Some(n) = &i.actor_name {
                    v["actorName"] = json!(n);
                }
                if let Some(c) = &i.context {
                    v["context"] = json!(c);
                }
                v
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------
// SubmitBridge (workflow-driver-submit-bridge.ts): per-session submit port. The model's
// submit_result call blocks in `respond` until the engine's verdict comes back through
// `on_verdict` (the Driver::respond_to_submit hook), which happens synchronously inside
// Engine::ask_submit_attempted. Routing identity (the instance) comes from the bridge, never
// from model input.
// ---------------------------------------------------------------------------

/// Verdict delivered to a waiting submit_result call (Nudge never parks: it starts a new turn).
#[derive(Debug, Clone, PartialEq)]
pub enum PortSubmitVerdict {
    Accept,
    Reject(Vec<Violation>),
}

/// TS `rejectWith`: a synthetic rejection so the handler renders a repairable error tool_result.
fn reject_with(message: &str) -> PortSubmitVerdict {
    PortSubmitVerdict::Reject(vec![Violation { path: "$".into(), expected: message.into(), got: "submit_result call".into() }])
}

#[derive(Default)]
struct SubmitSession {
    current_instance: Option<InstanceRef>,
    current_typed: bool,
    /// Set once the engine accepted this ask's result (the turn-end report is then suppressed).
    accepted: bool,
}

#[derive(Default)]
pub struct SubmitBridge {
    sessions: Mutex<HashMap<String, SubmitSession>>,
    /// instance key -> parked verdict slot (at most one per instance; TS `pendingSubmit`).
    slots: Mutex<HashMap<String, Arc<Slot<Result<PortSubmitVerdict, String>>>>>,
}

impl SubmitBridge {
    pub fn new() -> Self {
        Self::default()
    }

    /// Driver `startAsk`: registers the session's in-flight ask (resets per-ask state).
    pub fn ask_started(&self, session_id: &str, instance: &InstanceRef, typed: bool) {
        let mut sessions = self.sessions.lock().unwrap();
        let s = sessions.entry(session_id.to_string()).or_default();
        s.current_instance = Some(instance.clone());
        s.current_typed = typed;
        s.accepted = false;
    }

    /// Whether the engine accepted a result for the session's current ask (driver's
    /// `state.accepted`: the turn resolve then does not report ask_turn_ended).
    pub fn was_accepted(&self, session_id: &str) -> bool {
        self.sessions.lock().unwrap().get(session_id).map(|s| s.accepted).unwrap_or(false)
    }

    /// Driver `cancelAsk` (and turn-rejected): unblock a parked submit_result.
    pub fn ask_cancelled(&self, instance: &InstanceRef) {
        if let Some(slot) = self.slots.lock().unwrap().remove(&instance.key()) {
            slot.fill(Err("The ask was cancelled by the engine.".to_string()));
        }
    }

    /// Driver `respond_to_submit` hook: deliver the engine's verdict to the parked call.
    pub fn on_verdict(&self, session_id: &str, instance: &InstanceRef, verdict: &SubmitVerdict) {
        match verdict {
            SubmitVerdict::Accept => {
                if let Some(s) = self.sessions.lock().unwrap().get_mut(session_id) {
                    s.accepted = true;
                }
                if let Some(slot) = self.slots.lock().unwrap().remove(&instance.key()) {
                    slot.fill(Ok(PortSubmitVerdict::Accept));
                }
            }
            SubmitVerdict::Reject(violations) => {
                if let Some(slot) = self.slots.lock().unwrap().remove(&instance.key()) {
                    slot.fill(Ok(PortSubmitVerdict::Reject(violations.clone())));
                }
            }
            // Nudge starts a fresh turn on the same runtime; no parked submit is waiting.
            SubmitVerdict::Nudge => {}
        }
    }

    /// The session-level submit port (TS `makeSessionSubmitPort(...).respond`).
    pub fn respond(&self, session_id: &str, payload: &Value, engine: &mut Engine) -> Result<PortSubmitVerdict, String> {
        let (instance, slot) = {
            let mut sessions = self.sessions.lock().unwrap();
            let Some(s) = sessions.get_mut(session_id) else {
                return Ok(reject_with("no active ask is awaiting a submitted result"));
            };
            let Some(instance) = s.current_instance.clone() else {
                return Ok(reject_with("no active ask is awaiting a submitted result"));
            };
            // Untyped-ask guard (verbatim): a synthetic rejection so the model switches to plain
            // text, never reported to the engine (which would leave the caller parked forever).
            if !s.current_typed {
                return Ok(reject_with("this ask does not accept submit_result; provide your answer as your final message"));
            }
            let key = instance.key();
            let mut slots = self.slots.lock().unwrap();
            // Single-pending invariant: a previous parker (should not happen) is failed first.
            if let Some(old) = slots.remove(&key) {
                old.fill(Err("This submit was superseded by a newer submit.".to_string()));
            }
            let slot = Slot::new();
            slots.insert(key, slot.clone());
            (instance, slot)
        };
        // Synchronous report: the engine validates and answers through respond_to_submit ->
        // on_verdict in this call stack, so the slot is already filled when this returns.
        engine.ask_submit_attempted(&instance, payload);
        // If the engine ignored the attempt (ask no longer live) no verdict will ever come:
        // unpark instead of blocking forever.
        if self.slots.lock().unwrap().remove(&instance.key()).is_some() {
            return Err("the ask is no longer awaiting a submitted result".to_string());
        }
        slot.take()
    }
}

// ---------------------------------------------------------------------------
// EscalateBridge (workflow-driver-escalation.ts): per-session escalate port. `escalate` parks
// the question in the registry and blocks until the main agent's answer arrives through
// `resolve`. Early exits are normal tool results, never errors (an error would read as
// retryable and the model would keep hitting the same wall - the behavior this kills).
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum EscalateOutcome {
    /// The main agent answered; the actor's turn continues with this text.
    Answered { answer: String, qid: String },
    Refused { reason: &'static str, message: String },
}

#[derive(Default)]
struct EscalateSession {
    in_flight: bool,
    used: u32,
    /// qids parked by this session (several can park in one turn).
    qids: Vec<String>,
}

pub struct EscalateBridge {
    pub registry: EscalationRegistry,
    sessions: Mutex<HashMap<String, EscalateSession>>,
    slots: Mutex<HashMap<String, Arc<Slot<Result<String, String>>>>>,
    /// per-run monotonically increasing escalation sequence (qid's second segment).
    seq: Mutex<u32>,
    run_id: String,
}

impl EscalateBridge {
    pub fn new(run_id: impl Into<String>) -> Self {
        Self {
            registry: EscalationRegistry::new(),
            sessions: Mutex::new(HashMap::new()),
            slots: Mutex::new(HashMap::new()),
            seq: Mutex::new(0),
            run_id: run_id.into(),
        }
    }

    /// Driver `startAsk`: leftover parked questions of the previous ask are withdrawn (nobody
    /// will read their answers), and the per-ask budget resets.
    pub fn ask_started(&self, session_id: &str) {
        self.withdraw_session(session_id);
        let mut sessions = self.sessions.lock().unwrap();
        let s = sessions.entry(session_id.to_string()).or_default();
        s.in_flight = true;
        s.used = 0;
    }

    /// Driver `cancelAsk` / `onTurnRejected`: reject every parked question of the session so no
    /// escalate handler hangs inside a cancelled ask (the no-timeout escape hatch).
    pub fn ask_finished(&self, session_id: &str) {
        self.withdraw_session(session_id);
        if let Some(s) = self.sessions.lock().unwrap().get_mut(session_id) {
            s.in_flight = false;
        }
    }

    fn withdraw_session(&self, session_id: &str) {
        let qids = {
            let mut sessions = self.sessions.lock().unwrap();
            match sessions.get_mut(session_id) {
                Some(s) if !s.qids.is_empty() => std::mem::take(&mut s.qids),
                _ => return,
            }
        };
        let mut slots = self.slots.lock().unwrap();
        for qid in qids {
            self.registry.withdraw(&qid);
            if let Some(slot) = slots.remove(&qid) {
                slot.fill(Err(format!("Escalation {qid} was cancelled along with its ask.")));
            }
        }
    }

    /// Mint a globally unique question id `dwfq-<runId fragment>-<seq>`: the first fragment
    /// candidate not taken in the registry. The last candidate is the full runId, and
    /// "runId unique x per-run monotonic seq" is collision-free by construction, so the loop
    /// always terminates; all taken means two drivers share one runId (assembly error).
    fn mint_qid(&self) -> Result<String, String> {
        let mut seq = self.seq.lock().unwrap();
        *seq += 1;
        let seq = *seq;
        for fragment in question_id_fragments(&self.run_id) {
            let candidate = format!("dwfq-{fragment}-{seq}");
            if !self.registry.is_taken(&candidate) {
                return Ok(candidate);
            }
        }
        Err(format!(
            "Cannot mint a free escalation question id for run {} (seq={seq}): every candidate is already taken in the registry. Two drivers may be sharing one runId.",
            self.run_id
        ))
    }

    /// The session-level escalate port (TS `makeSessionEscalatePort(...).escalate`).
    /// `actor` is the refToString form, `actor_name` the engine's effective name (None =
    /// anonymous, never a synthesized label). `asked_at` is read ONCE by the caller and shared
    /// by the parked record and the event. `record` journals the escalation-raised event; if it
    /// fails the question is withdrawn and the error returned (parking on an invisible question
    /// would block the actor forever).
    pub fn escalate(
        &self,
        session_id: &str,
        actor: &str,
        actor_name: Option<&str>,
        question: &str,
        context: Option<&str>,
        asked_at: i64,
        record: &mut dyn FnMut(Value) -> Result<(), String>,
    ) -> Result<EscalateOutcome, String> {
        {
            let mut sessions = self.sessions.lock().unwrap();
            let Some(s) = sessions.get_mut(session_id) else {
                return Ok(EscalateOutcome::Refused { reason: "no_active_ask", message: ESCALATION_NO_ACTIVE_ASK.to_string() });
            };
            if !s.in_flight {
                return Ok(EscalateOutcome::Refused { reason: "no_active_ask", message: ESCALATION_NO_ACTIVE_ASK.to_string() });
            }
            if s.used >= MAX_ESCALATIONS_PER_ASK {
                return Ok(EscalateOutcome::Refused { reason: "budget_exhausted", message: ESCALATION_BUDGET_EXHAUSTED.to_string() });
            }
            s.used += 1;
        }
        let qid = self.mint_qid()?;
        let slot = Slot::new();
        self.slots.lock().unwrap().insert(qid.clone(), slot.clone());
        self.sessions.lock().unwrap().get_mut(session_id).map(|s| s.qids.push(qid.clone()));
        // Blank context is absent (models often send ""; in an event it is just noise).
        let context = context.map(str::trim).filter(|c| !c.is_empty()).map(str::to_string);
        let input = ParkedQuestionInput {
            qid: qid.clone(),
            run_id: self.run_id.clone(),
            actor: actor.to_string(),
            actor_name: actor_name.map(str::to_string),
            question: question.to_string(),
            context: context.clone(),
            asked_at,
        };
        {
            let slot = slot.clone();
            self.registry.park(input, move |answer| slot.fill(Ok(answer)));
        }
        let mut event = json!({"type": "escalation-raised", "qid": qid, "actor": actor, "question": question, "askedAt": asked_at});
        if let Some(n) = actor_name {
            event["actorName"] = json!(n);
        }
        if let Some(c) = &context {
            event["context"] = json!(c);
        }
        if let Err(e) = record(event) {
            // No durable record of the question: withdraw the registration and fail the call,
            // more honest than parking on a question nobody can see.
            self.registry.withdraw(&qid);
            self.slots.lock().unwrap().remove(&qid);
            self.sessions.lock().unwrap().get_mut(session_id).map(|s| s.qids.retain(|q| q != &qid));
            return Err(e);
        }
        match slot.take() {
            Ok(answer) => Ok(EscalateOutcome::Answered { answer, qid }),
            Err(e) => Err(e),
        }
    }

    /// Run-service entry (`DynamicWorkflowRunPort.resolve_question`): route the answer to the
    /// parked actor. The three structured refusals come from the registry, which alone knows
    /// whether a qid never existed, was answered, or left with its ask. Run status never
    /// changes: an escalation is a slow tool call inside an ask, not a run lifecycle event.
    pub fn resolve(&self, qid: &str, answer: &str) -> ResolveOutcome {
        self.registry.resolve(qid, answer)
    }

    /// The run's parked questions, in asking order (the `pendingQuestions` snapshot source).
    pub fn pending_questions(&self) -> Vec<Value> {
        self.registry.pending_for(&self.run_id)
    }
}
