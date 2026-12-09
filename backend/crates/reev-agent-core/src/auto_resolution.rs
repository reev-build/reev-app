//! AskUserQuestion auto-resolution: a question nobody answers continues the turn instead of cancelling it.
//!
//! Ported from the reference's interaction registry (`V4InteractionRegistry`, zcode.cjs 621906-622166), and
//! deliberately narrow:
//!
//! - **Questions only.** A permission prompt never gets a countdown: the reference's eligibility test is
//!   `kind === "askUserQuestion" ? enabled : false`, so an unanswered approval keeps denying with "no answer"
//!   after the permission timeout. The two waits are governed by two different numbers on purpose.
//! - **Two clocks.** Nothing is shown for the first 60 s (`hiddenGrace`); the deadline is 300 s from the start,
//!   so the visible countdown is the last four minutes. The grace state carries `visibleAt` *and* `deadlineAt`
//!   from the start, so moving to `visibleCountdown` changes the name and nothing else.
//! - **The deadline accepts, it does not cancel.** At `deadlineAt` the question is answered
//!   `{action: "accept", content: {answers: {}}}`: no option is chosen, no answer is invented, and the turn
//!   continues. That is what makes the "a prompt must not pin the turn" rule survive with the switch on.
//! - **Switching off snoozes what is running.** It is not "stop starting new timers": every pending question
//!   becomes ineligible and every live countdown becomes `snoozed`, keeping `startedAt` and gaining
//!   `snoozedAt`, and the count is the command's answer.
//! - **Switching on restarts nothing.** Only questions registered after the switch starts counting; one that is
//!   already snoozed stays snoozed, because the person paused it.
//! - **Two entry points, and the handshake loses.** The explicit workspace command marks itself applied; the
//!   session-start handshake returns 0 without touching anything once that mark is set, so a late handshake
//!   cannot overwrite a newer setting.
//!
//! One thing this file does *not* do: persist. The reference awaits persistence before acknowledging a disable;
//! this engine is synchronous, so the update callback is called and returns, and the durable record is the
//! host's to write (the wire half of this feature).
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// No UI at all for this long (reference `ASK_USER_QUESTION_HIDDEN_GRACE_MS`).
pub const HIDDEN_GRACE: Duration = Duration::from_secs(60);
/// From the start of the wait to the answer (reference `ASK_USER_QUESTION_AUTO_RESOLUTION_MS`).
pub const AUTO_RESOLUTION_DEADLINE: Duration = Duration::from_secs(300);

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    HiddenGrace,
    VisibleCountdown,
    Snoozed,
}

impl Phase {
    /// The reference's `state` discriminator, verbatim.
    pub fn as_str(&self) -> &'static str {
        match self {
            Phase::HiddenGrace => "hiddenGrace",
            Phase::VisibleCountdown => "visibleCountdown",
            Phase::Snoozed => "snoozed",
        }
    }
}

/// What the interaction carries while it is waiting: the reference's `interactionAutoResolutionSchema`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub phase: Phase,
    pub started_at_ms: u64,
    /// Set from the start, in both counting states.
    pub visible_at_ms: u64,
    pub deadline_at_ms: u64,
    /// Only on `Snoozed`.
    pub snoozed_at_ms: Option<u64>,
}

impl State {
    pub fn to_json(&self) -> serde_json::Value {
        match self.phase {
            Phase::HiddenGrace | Phase::VisibleCountdown => serde_json::json!({
                "state": self.phase.as_str(),
                "startedAt": self.started_at_ms,
                "visibleAt": self.visible_at_ms,
                "deadlineAt": self.deadline_at_ms,
            }),
            Phase::Snoozed => serde_json::json!({
                "state": self.phase.as_str(),
                "startedAt": self.started_at_ms,
                "snoozedAt": self.snoozed_at_ms,
            }),
        }
    }
}

/// One waiting question. The wait loop holds the same slot the registry holds, so a disable from another
/// thread is seen on the loop's next tick without a channel between them.
#[derive(Debug)]
pub struct Slot {
    state: Mutex<Option<State>>,
    eligible: AtomicBool,
}

impl Slot {
    pub fn snapshot(&self) -> Option<State> {
        *self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn is_eligible(&self) -> bool {
        self.eligible.load(Ordering::SeqCst)
    }

    /// The grace is over: report the state the caller should show. Only the name changes.
    pub fn advance(&self, now: u64) -> Option<State> {
        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(st) = *g {
            if st.phase == Phase::HiddenGrace && now >= st.visible_at_ms {
                let next = State { phase: Phase::VisibleCountdown, ..st };
                *g = Some(next);
                return Some(next);
            }
        }
        *g
    }

    /// True once the deadline has passed on a state that is still counting. A snoozed slot never fires.
    pub fn is_due(&self, now: u64) -> bool {
        matches!(self.snapshot(), Some(st) if st.phase != Phase::Snoozed && now >= st.deadline_at_ms)
    }

    /// Convert a live countdown to snoozed. False when there was nothing to snooze.
    fn snooze(&self, now: u64) -> bool {
        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        match *g {
            Some(st) if st.phase != Phase::Snoozed => {
                *g = Some(State { phase: Phase::Snoozed, snoozed_at_ms: Some(now), ..st });
                true
            }
            _ => false,
        }
    }

    fn activate(&self, now: u64, grace: Duration, deadline: Duration) -> bool {
        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if g.is_some() || !self.is_eligible() {
            return false;
        }
        *g = Some(State {
            phase: Phase::HiddenGrace,
            started_at_ms: now,
            visible_at_ms: now + grace.as_millis() as u64,
            deadline_at_ms: now + deadline.as_millis() as u64,
            snoozed_at_ms: None,
        });
        true
    }
}

type UpdateFn = Arc<dyn Fn(&str, &State) + Send + Sync>;
/// (sessionId, requestId, the state to show). Separate from [`UpdateFn`] because it carries the
/// session the client needs and the update callback does not.
type EmitFn = Arc<dyn Fn(&str, &str, &State) + Send + Sync>;

/// The registry the question wait consults, and the thing a settings change talks to.
pub struct AutoResolution {
    enabled: AtomicBool,
    /// The explicit workspace command has been seen; the session-start handshake must not override it after.
    command_applied: AtomicBool,
    grace: Duration,
    deadline: Duration,
    slots: Mutex<HashMap<String, Arc<Slot>>>,
    /// Per-session order, so only the head counts (reference: `activateHead`).
    queues: Mutex<HashMap<String, Vec<String>>>,
    /// requestId -> sessionId, so a change to a slot can name the session it belongs to: the update
    /// callback only gets the requestId, and the thing that tells the app needs both. Inserted on
    /// register and removed on unregister, so a resolved question leaves nothing behind.
    owners: Mutex<HashMap<String, String>>,
    on_update: Mutex<Option<UpdateFn>>,
    /// Where a change goes when the host wants to tell a client. (sessionId, requestId, the state).
    on_emit: Mutex<Option<EmitFn>>,
}

impl std::fmt::Debug for AutoResolution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AutoResolution")
            .field("enabled", &self.is_enabled())
            .field("grace", &self.grace)
            .field("deadline", &self.deadline)
            .finish()
    }
}

impl AutoResolution {
    /// Enabled, with the reference's clocks. A test passes shorter ones; production passes nothing.
    pub fn new(grace: Duration, deadline: Duration) -> Arc<Self> {
        Arc::new(Self {
            enabled: AtomicBool::new(true),
            command_applied: AtomicBool::new(false),
            grace,
            deadline,
            slots: Mutex::new(HashMap::new()),
            queues: Mutex::new(HashMap::new()),
            owners: Mutex::new(HashMap::new()),
            on_update: Mutex::new(None),
            on_emit: Mutex::new(None),
        })
    }

    pub fn with_defaults() -> Arc<Self> {
        Self::new(HIDDEN_GRACE, AUTO_RESOLUTION_DEADLINE)
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }

    /// Where a durable update goes: (requestId, the state to store). The wire half of this feature owns what
    /// it does with it; this file only guarantees it is called on every change.
    pub fn set_on_update(&self, f: UpdateFn) {
        *self.on_update.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }

    /// Where a state change goes when the host wants to tell a client: the badge's ring has to move
    /// when the grace ends or a question is snoozed, and nothing else in the engine does that.
    pub fn set_emitter(&self, f: EmitFn) {
        *self.on_emit.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }

    /// The session a question belongs to. Present from register to unregister.
    pub fn session_of(&self, id: &str) -> Option<String> {
        self.owners.lock().unwrap_or_else(|e| e.into_inner()).get(id).cloned()
    }

    /// How many questions the registry is tracking. A resolved question must leave nothing here.
    pub fn tracked(&self) -> usize {
        self.owners.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    fn notify(&self, id: &str, st: &State) {
        let f = self.on_update.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(f) = f {
            f(id, st);
        }
        let emit = self.on_emit.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(emit) = emit {
            if let Some(sid) = self.session_of(id) {
                emit(&sid, id, st);
            }
        }
    }

    /// Register a waiting question. Eligible only when the switch is on at this moment, which is what makes
    /// re-enabling start nothing that was already waiting.
    pub fn register(&self, session_id: &str, id: &str) -> Arc<Slot> {
        let slot = Arc::new(Slot { state: Mutex::new(None), eligible: AtomicBool::new(self.is_enabled()) });
        self.slots.lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string(), slot.clone());
        self.owners.lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string(), session_id.to_string());
        {
            let mut q = self.queues.lock().unwrap_or_else(|e| e.into_inner());
            q.entry(session_id.to_string()).or_default().push(id.to_string());
        }
        self.activate_head(session_id);
        slot
    }

    pub fn unregister(&self, session_id: &str, id: &str) {
        self.slots.lock().unwrap_or_else(|e| e.into_inner()).remove(id);
        self.owners.lock().unwrap_or_else(|e| e.into_inner()).remove(id);
        {
            let mut q = self.queues.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(v) = q.get_mut(session_id) {
                v.retain(|x| x != id);
                if v.is_empty() {
                    q.remove(session_id);
                }
            }
        }
        self.activate_head(session_id);
    }

    /// Only the head of a session's queue counts; a second question waits its turn with no state of its own.
    fn activate_head(&self, session_id: &str) {
        let head = {
            let q = self.queues.lock().unwrap_or_else(|e| e.into_inner());
            q.get(session_id).and_then(|v| v.first().cloned())
        };
        let Some(head) = head else { return };
        let slot = self.slots.lock().unwrap_or_else(|e| e.into_inner()).get(&head).cloned();
        let Some(slot) = slot else { return };
        if slot.activate(now_ms(), self.grace, self.deadline) {
            if let Some(st) = slot.snapshot() {
                self.notify(&head, &st);
            }
        }
    }

    /// Tell the update callback where this slot is now. The wait loop calls it when it moves a state
    /// (the grace ending), because that transition belongs to the clock, not to a command.
    pub fn publish(&self, id: &str) {
        if let Some(st) = self.state_of(id) {
            self.notify(id, &st);
        }
    }

    pub fn state_of(&self, id: &str) -> Option<State> {
        self.slots.lock().unwrap_or_else(|e| e.into_inner()).get(id).and_then(|s| s.snapshot())
    }

    /// Snooze one waiting question, the per-interaction affordance. False when there is nothing to
    /// snooze: no slot for this id (a permission prompt never gets one), a question queued behind
    /// the head that is not counting yet, or one that is already snoozed. The reference offers the
    /// tap only on a live countdown and refuses the other cases, which is what this bool carries -
    /// a caller that answers "accepted" to all four is telling the client something untrue.
    pub fn snooze_one(&self, id: &str) -> bool {
        let slot = self.slots.lock().unwrap_or_else(|e| e.into_inner()).get(id).cloned();
        let Some(slot) = slot else { return false };
        if !slot.snooze(now_ms()) {
            return false;
        }
        if let Some(st) = slot.snapshot() {
            self.notify(id, &st);
        }
        true
    }

    /// The explicit workspace command. Returns how many live countdowns it snoozed.
    pub fn set_enabled(&self, enabled: bool) -> usize {
        self.command_applied.store(true, Ordering::SeqCst);
        self.apply(enabled)
    }

    /// The session-start handshake. Applies only until an explicit command has been seen.
    pub fn initialize(&self, enabled: bool) -> usize {
        if self.command_applied.load(Ordering::SeqCst) {
            return 0;
        }
        self.apply(enabled)
    }

    /// Turning off snoozes every live countdown and makes every pending question ineligible; turning on
    /// restarts nothing.
    pub fn apply(&self, enabled: bool) -> usize {
        self.enabled.store(enabled, Ordering::SeqCst);
        if enabled {
            return 0;
        }
        let now = now_ms();
        let slots: Vec<(String, Arc<Slot>)> = {
            let g = self.slots.lock().unwrap_or_else(|e| e.into_inner());
            g.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
        };
        let mut snoozed = 0;
        for (id, slot) in slots {
            slot.eligible.store(false, Ordering::SeqCst);
            if slot.snooze(now) {
                snoozed += 1;
                if let Some(st) = slot.snapshot() {
                    self.notify(&id, &st);
                }
            }
        }
        snoozed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fast() -> Arc<AutoResolution> {
        AutoResolution::new(Duration::from_millis(80), Duration::from_millis(200))
    }

    #[test]
    fn the_production_clocks_are_the_reference_ones() {
        let r = AutoResolution::with_defaults();
        assert_eq!(r.grace, Duration::from_secs(60));
        assert_eq!(r.deadline, Duration::from_secs(300));
        assert!(r.is_enabled(), "the reference's registry starts enabled");
    }

    #[test]
    fn a_question_starts_in_the_hidden_grace_with_both_instants() {
        let r = fast();
        let slot = r.register("s", "q1");
        let st = slot.snapshot().expect("head of the queue counts");
        assert_eq!(st.phase, Phase::HiddenGrace);
        assert_eq!(st.visible_at_ms - st.started_at_ms, 80);
        assert_eq!(st.deadline_at_ms - st.started_at_ms, 200);
        assert_eq!(st.snoozed_at_ms, None);
    }

    #[test]
    fn only_the_head_of_a_session_counts() {
        let r = fast();
        let head = r.register("s", "q1");
        let second = r.register("s", "q2");
        assert!(head.snapshot().is_some());
        assert!(second.snapshot().is_none(), "the second question waits its turn");
        r.unregister("s", "q1");
        assert!(second.snapshot().is_some(), "when the head leaves, the next one starts");
    }

    #[test]
    fn the_grace_ends_without_moving_the_deadline() {
        let r = fast();
        let slot = r.register("s", "q1");
        let before = slot.snapshot().unwrap();
        std::thread::sleep(Duration::from_millis(110));
        let after = slot.advance(now_ms()).unwrap();
        assert_eq!(after.phase, Phase::VisibleCountdown);
        assert_eq!(after.started_at_ms, before.started_at_ms, "only the name changes");
        assert_eq!(after.visible_at_ms, before.visible_at_ms);
        assert_eq!(after.deadline_at_ms, before.deadline_at_ms);
        assert!(slot.is_due(now_ms() + 1_000));
    }

    #[test]
    fn switching_off_snoozes_what_is_counting_and_switching_on_restarts_nothing() {
        let r = fast();
        let slot = r.register("s", "q1");
        assert_eq!(r.set_enabled(false), 1, "the live countdown is snoozed, and counted");
        let st = slot.snapshot().unwrap();
        assert_eq!(st.phase, Phase::Snoozed);
        assert!(st.snoozed_at_ms.is_some());
        assert!(!slot.is_due(now_ms() + 10_000), "a snoozed question never fires");
        assert_eq!(r.set_enabled(true), 0);
        assert_eq!(slot.snapshot().unwrap().phase, Phase::Snoozed, "re-enabling does not restart a paused question");
        let fresh = r.register("s2", "q2");
        assert!(fresh.snapshot().is_some(), "a question registered after the switch does count");
    }

    #[test]
    fn snoozing_one_question_refuses_everything_that_is_not_counting() {
        let r = fast();
        assert!(!r.snooze_one("nope"), "no slot at all - the shape a permission prompt has");
        let head = r.register("s", "q1");
        let second = r.register("s", "q2");
        assert!(r.snooze_one("q1"), "a live countdown snoozes");
        let st = head.snapshot().unwrap();
        assert_eq!(st.phase, Phase::Snoozed);
        assert!(st.snoozed_at_ms.is_some());
        assert!(!head.is_due(now_ms() + 10_000), "a snoozed question never fires");
        assert!(!r.snooze_one("q1"), "already snoozed");
        assert!(!r.snooze_one("q2"), "queued behind the head, so not counting yet");
        assert!(second.snapshot().is_none());
        assert!(r.is_enabled(), "a per-question snooze leaves the workspace switch alone");
    }

    #[test]
    fn a_resolved_question_leaves_nothing_behind_and_a_change_names_its_session() {
        let r = fast();
        let seen: Arc<Mutex<Vec<(String, String, Phase)>>> = Arc::new(Mutex::new(vec![]));
        let s2 = seen.clone();
        r.set_emitter(Arc::new(move |sid, rid, st| s2.lock().unwrap().push((sid.to_string(), rid.to_string(), st.phase))));
        assert_eq!(r.tracked(), 0, "nothing is tracked before a question arrives");
        r.register("s", "q1");
        assert_eq!(r.tracked(), 1, "a waiting question is tracked");
        assert_eq!(r.session_of("q1").as_deref(), Some("s"));
        assert!(r.snooze_one("q1"), "the snooze moves the state");
        r.unregister("s", "q1");
        assert_eq!(r.tracked(), 0, "a resolved question leaves no entry: this map must not grow");
        assert_eq!(r.session_of("q1"), None);
        let got = seen.lock().unwrap().clone();
        assert!(got.iter().all(|(sid, _, _)| sid == "s"), "every change names its session: {got:?}");
        assert!(got.iter().any(|(_, _, p)| *p == Phase::Snoozed), "the snooze was emitted: {got:?}");
    }

    #[test]
    fn the_handshake_cannot_override_an_explicit_command() {
        let r = fast();
        assert_eq!(r.set_enabled(false), 0);
        assert_eq!(r.initialize(true), 0, "a late handshake applies nothing");
        assert!(!r.is_enabled(), "and does not turn the setting back on");
        let r2 = fast();
        assert_eq!(r2.initialize(false), 0, "before any command the handshake does apply");
        assert!(!r2.is_enabled());
    }

    #[test]
    fn every_change_reaches_the_update_callback() {
        let r = fast();
        let seen: Arc<Mutex<Vec<(String, Phase)>>> = Arc::new(Mutex::new(vec![]));
        let s2 = seen.clone();
        r.set_on_update(Arc::new(move |id, st| s2.lock().unwrap().push((id.to_string(), st.phase))));
        let slot = r.register("s", "q1");
        std::thread::sleep(Duration::from_millis(110));
        let st = slot.advance(now_ms()).unwrap();
        r.notify("q1", &st);
        r.set_enabled(false);
        let got = seen.lock().unwrap().clone();
        assert_eq!(got.first().map(|x| x.1), Some(Phase::HiddenGrace));
        assert!(got.iter().any(|x| x.1 == Phase::VisibleCountdown));
        assert_eq!(got.last().map(|x| x.1), Some(Phase::Snoozed));
    }
}
