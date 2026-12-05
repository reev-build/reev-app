//! Resident off-peak executions (port of `offPeakResidentExecutions.ts`), as a synchronous state machine.
//!
//! The host only links a resident execution with its ticket requests; the work list and completion
//! decision stay with the CLI/backend. Promises become blocking calls: `ready` is a latch
//! (Mutex+Condvar) opened by `admitted()` or `dispose()`. No lock is held while a dependency or a
//! registration callback runs. Std threads only.
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex};

pub type Res<T> = Result<T, String>;

#[derive(Debug, Clone, PartialEq)]
pub enum Control {
    ReplaceTicket { session_id: String, execution_id: String, renewal_id: u64, ticket_id: String, request_auth: Value },
    Cancel { session_id: String, execution_id: String },
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlResult {
    pub accepted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Lifecycle {
    TicketNeeded { renewal_id: u64 },
    UserTakeover,
    Completed { outcome: Value },
    TicketReleased { ticket_id: String },
    StateChanged,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub off_peak_task_id: String,
    pub execution_id: String,
    pub session_id: String,
    pub kind: Lifecycle,
}

pub trait Deps: Send + Sync {
    /// Re-queue / re-request a ticket; `current` says whether the run is still the one that asked.
    fn renew(&self, task_id: &str, current: &dyn Fn() -> bool) -> Res<()>;
    fn takeover(&self, task_id: &str) -> Res<()>;
    fn release(&self, ticket_id: &str) -> Res<()>;
}
pub trait Registration: Send + Sync {
    fn control(&self, c: Control) -> Res<ControlResult>;
    fn complete(&self, outcome: &Value) -> Res<()>;
    fn disposed(&self) {}
}

pub struct RegisterInput {
    pub off_peak_task_id: String,
    pub execution_id: String,
    pub session_id: String,
    pub ticket_id: String,
    pub reg: Arc<dyn Registration>,
}

#[derive(Clone)]
struct Delivery {
    control: Control,
    renewal_id: u64,
    ticket_id: String,
    previous_ticket_id: String,
    in_flight: bool,
}

struct St {
    ticket_id: String,
    discarded: bool,
    user_owned: bool,
    terminal: bool,
    renewal_id: Option<u64>,
    delivery: Option<Delivery>,
    completed_written: bool,
    released: HashSet<String>,
}
struct Run {
    task_id: String,
    execution_id: String,
    session_id: String,
    reg: Arc<dyn Registration>,
    st: Mutex<St>,
    ready: Mutex<bool>,
    cv: Condvar,
}
impl Run {
    fn admit(&self) {
        *self.ready.lock().unwrap_or_else(|e| e.into_inner()) = true;
        self.cv.notify_all();
    }
    /// Wait until the run is admitted (or disposed). Returns false when the deadline passes first.
    ///
    /// A run that is registered and then never admitted parks this thread forever, and a parked thread on
    /// the event path is silent: the task never progresses, nothing errors, nothing is logged. So the wait
    /// is bounded and the caller turns a timeout into a named failure - the same shape as any other
    /// "asked and got no answer" fault, rather than an infinite wait that looks like work in progress.
    fn wait_ready(&self, timeout: std::time::Duration) -> bool {
        let deadline = std::time::Instant::now() + timeout;
        let mut g = self.ready.lock().unwrap_or_else(|e| e.into_inner());
        while !*g {
            let now = std::time::Instant::now();
            if now >= deadline {
                return false;
            }
            g = self.cv.wait_timeout(g, deadline - now).unwrap_or_else(|e| e.into_inner()).0;
        }
        true
    }
    fn st(&self) -> std::sync::MutexGuard<'_, St> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn discarded(&self) -> bool {
        self.st().discarded
    }
}

pub struct Handle {
    run: Arc<Run>,
    owner: OffPeakResidentExecutions,
}
impl Handle {
    pub fn admitted(&self) {
        self.run.admit();
    }
    pub fn dispose(&self) {
        self.run.st().discarded = true;
        self.run.admit();
        let mut m = self.owner.runs.lock().unwrap_or_else(|e| e.into_inner());
        if m.get(&self.run.task_id).map(|r| Arc::ptr_eq(r, &self.run)).unwrap_or(false) {
            m.remove(&self.run.task_id);
        }
    }
}

/// How long a caller on the event or ticket path waits for a run to be admitted before it gives up.
/// Admission happens when the session for the run is ready, which is seconds; anything near this bound is
/// a run that will never be admitted, and waiting longer only hides that.
pub const ADMISSION_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

#[derive(Clone)]
pub struct OffPeakResidentExecutions {
    runs: Arc<Mutex<HashMap<String, Arc<Run>>>>,
    deps: Arc<dyn Deps>,
    admission_timeout: std::time::Duration,
}

impl OffPeakResidentExecutions {
    pub fn new(deps: Arc<dyn Deps>) -> Self {
        Self { runs: Arc::default(), deps, admission_timeout: ADMISSION_TIMEOUT }
    }
    /// Test seam: the same code path with a deadline short enough to exercise.
    pub fn with_admission_timeout(mut self, d: std::time::Duration) -> Self {
        self.admission_timeout = d;
        self
    }
    /// Give up on a run that was never admitted: mark it discarded, drop it from the map so a later
    /// `admitted()` cannot resurrect it, and return the named failure for the caller.
    fn abandon(&self, run: &Arc<Run>, path: &str) -> String {
        run.st().discarded = true;
        run.admit();
        {
            let mut m = self.runs.lock().unwrap_or_else(|e| e.into_inner());
            if m.get(&run.task_id).map(|r| Arc::ptr_eq(r, run)).unwrap_or(false) {
                m.remove(&run.task_id);
            }
        }
        format!(
            "fault.offpeak.admissionTimeout: no admission within {}ms on the {path} path; run {} was registered but never admitted or disposed, so it was abandoned",
            self.admission_timeout.as_millis(),
            run.task_id
        )
    }
    fn get(&self, id: &str) -> Option<Arc<Run>> {
        self.runs.lock().unwrap_or_else(|e| e.into_inner()).get(id).cloned()
    }

    pub fn register(&self, i: RegisterInput) -> Res<Handle> {
        let mut m = self.runs.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(p) = m.get(&i.off_peak_task_id) {
            let s = p.st();
            if !s.terminal && !s.discarded {
                return Err("off_peak_execution_already_registered".into());
            }
        }
        let run = Arc::new(Run {
            task_id: i.off_peak_task_id.clone(),
            execution_id: i.execution_id,
            session_id: i.session_id,
            reg: i.reg,
            st: Mutex::new(St { ticket_id: i.ticket_id, discarded: false, user_owned: false, terminal: false, renewal_id: None, delivery: None, completed_written: false, released: HashSet::new() }),
            ready: Mutex::new(false),
            cv: Condvar::new(),
        });
        m.insert(i.off_peak_task_id, run.clone());
        Ok(Handle { run, owner: self.clone() })
    }

    /// True while renewing is still valid for the run that was current when the guard was taken.
    pub fn retake_guard(&self, task_id: &str) -> impl Fn() -> bool + Send + Sync {
        let me = self.clone();
        let id = task_id.to_string();
        let run = self.get(task_id);
        let rid = run.as_ref().and_then(|r| r.st().renewal_id);
        move || match &run {
            Some(r) => {
                me.get(&id).map(|c| Arc::ptr_eq(&c, r)).unwrap_or(false) && {
                    let s = r.st();
                    !s.discarded && !s.user_owned && !s.terminal && s.delivery.is_none() && rid.is_some() && s.renewal_id == rid
                }
            }
            None => me.get(&id).is_none(),
        }
    }

    pub fn is_user_owned(&self, id: &str) -> bool {
        self.get(id).map(|r| r.st().user_owned).unwrap_or(false)
    }
    pub fn has(&self, id: &str) -> bool {
        self.get(id).is_some()
    }
    pub fn discard_ticket(&self, ticket_id: &str) -> Res<()> {
        self.deps.release(ticket_id)
    }

    pub fn handle(&self, ev: Event) -> Res<()> {
        let Some(run) = self.get(&ev.off_peak_task_id) else { return Ok(()) };
        if run.discarded() || run.execution_id != ev.execution_id || run.session_id != ev.session_id {
            return Ok(());
        }
        {
            let mut s = run.st();
            match &ev.kind {
                Lifecycle::TicketNeeded { renewal_id } => {
                    if s.user_owned || s.terminal || *renewal_id <= s.renewal_id.unwrap_or(0) {
                        return Ok(());
                    }
                    // the CLI already started the next renewal: a late ACK must not rewrite ticket ownership
                    s.delivery = None;
                    s.renewal_id = Some(*renewal_id);
                }
                Lifecycle::UserTakeover => {
                    s.user_owned = true;
                    s.renewal_id = None;
                }
                Lifecycle::Completed { .. } => {
                    if s.terminal {
                        return Ok(());
                    }
                    s.terminal = true;
                    s.renewal_id = None;
                }
                _ => {}
            }
        }
        if !run.wait_ready(self.admission_timeout) {
            return Err(self.abandon(&run, "event"));
        }
        if run.discarded() {
            return Ok(());
        }
        match ev.kind {
            Lifecycle::TicketNeeded { .. } => {
                let cur = self.retake_guard(&ev.off_peak_task_id);
                if cur() {
                    self.deps.renew(&ev.off_peak_task_id, &cur)?;
                }
                Ok(())
            }
            Lifecycle::UserTakeover => self.deps.takeover(&ev.off_peak_task_id),
            Lifecycle::TicketReleased { ticket_id } => {
                self.deps.release(&ticket_id)?;
                run.st().released.insert(ticket_id);
                self.finish(&run);
                Ok(())
            }
            Lifecycle::Completed { outcome } => {
                run.reg.complete(&outcome)?;
                run.st().completed_written = true;
                self.finish(&run);
                Ok(())
            }
            Lifecycle::StateChanged => Ok(()),
        }
    }

    /// A new ticket arrived for the task. Returns the session id when the run is known.
    pub fn deliver_ticket(&self, task_id: &str, ticket_id: &str, request_auth: &Value) -> Res<Option<String>> {
        let Some(run) = self.get(task_id) else { return Ok(None) };
        if run.discarded() {
            return Ok(None);
        }
        if !run.wait_ready(self.admission_timeout) {
            return Err(self.abandon(&run, "ticket"));
        }
        if run.discarded() {
            return Ok(None);
        }
        let pending = run.st().delivery.clone();
        if let Some(d) = pending {
            if d.ticket_id != ticket_id {
                self.deps.release(ticket_id)?;
            }
            let still = run.st().delivery.as_ref().map(|x| x.ticket_id == d.ticket_id && x.renewal_id == d.renewal_id).unwrap_or(false);
            if still {
                self.send_ticket(&run)?;
            }
            return Ok(Some(run.session_id.clone()));
        }
        let (rid, blocked, current_ticket) = {
            let s = run.st();
            (s.renewal_id, s.user_owned || s.terminal, s.ticket_id.clone())
        };
        let Some(renewal_id) = rid.filter(|_| !blocked) else {
            if ticket_id != current_ticket {
                self.deps.release(ticket_id)?;
            }
            return Ok(Some(run.session_id.clone()));
        };
        // the CLI may finish right after installing: register the ticket before sending so the old ticket's
        // release cannot close the run by mistake
        {
            let mut s = run.st();
            let previous = s.ticket_id.clone();
            s.delivery = Some(Delivery {
                control: Control::ReplaceTicket { session_id: run.session_id.clone(), execution_id: run.execution_id.clone(), renewal_id, ticket_id: ticket_id.into(), request_auth: request_auth.clone() },
                renewal_id,
                ticket_id: ticket_id.into(),
                previous_ticket_id: previous,
                in_flight: false,
            });
            s.ticket_id = ticket_id.into();
        }
        self.send_ticket(&run)?;
        Ok(Some(run.session_id.clone()))
    }

    /// Re-send unconfirmed ticket controls (same command only). Returns the first error.
    pub fn retry_pending_tickets(&self) -> Res<()> {
        let runs: Vec<Arc<Run>> = self.runs.lock().unwrap_or_else(|e| e.into_inner()).values().cloned().collect();
        let mut first = Ok(());
        for r in runs {
            let has = r.st().delivery.is_some();
            if has {
                if let Err(e) = self.send_ticket(&r) {
                    if first.is_ok() {
                        first = Err(e);
                    }
                }
            }
        }
        first
    }

    fn send_ticket(&self, run: &Arc<Run>) -> Res<()> {
        let d = {
            let mut s = run.st();
            match s.delivery.as_mut() {
                // a send for this delivery is already running: do not duplicate the control command
                Some(d) if d.in_flight => return Ok(()),
                Some(d) => {
                    d.in_flight = true;
                    d.clone()
                }
                None => return Ok(()),
            }
        };
        let r = self.confirm_ticket(run, &d);
        if let Some(x) = run.st().delivery.as_mut() {
            if x.renewal_id == d.renewal_id && x.ticket_id == d.ticket_id {
                x.in_flight = false;
            }
        }
        r
    }

    fn same(run: &Run, d: &Delivery) -> bool {
        run.st().delivery.as_ref().map(|x| x.ticket_id == d.ticket_id && x.renewal_id == d.renewal_id).unwrap_or(false)
    }

    fn confirm_ticket(&self, run: &Arc<Run>, d: &Delivery) -> Res<()> {
        // an RPC error does not prove the CLI missed the ticket: keep the ticket, retake_guard blocks re-queueing
        let result = run.reg.control(d.control.clone())?;
        if run.discarded() || !Self::same(run, d) {
            return Ok(());
        }
        run.st().delivery = None;
        if result.accepted {
            let mut s = run.st();
            if s.renewal_id == Some(d.renewal_id) {
                s.renewal_id = None;
            }
            return Ok(());
        }
        run.st().ticket_id = d.previous_ticket_id.clone();
        self.deps.release(&d.ticket_id)?;
        self.finish(run);
        let (uo, term) = {
            let s = run.st();
            (s.user_owned, s.terminal)
        };
        if !uo && !term {
            // only an explicit rejection may ask again, through the same renewal entry point
            let g = self.retake_guard(&run.task_id);
            self.deps.renew(&run.task_id, &g)?;
            return Err("off_peak_ticket_handoff_rejected".into());
        }
        Ok(())
    }

    pub fn cancel(&self, task_id: &str) -> Res<bool> {
        let Some(run) = self.get(task_id) else { return Ok(false) };
        if run.discarded() {
            return Ok(false);
        }
        {
            let mut s = run.st();
            s.renewal_id = None;
            s.user_owned = true;
        }
        // registered before first admission: an early control would be rejected and the cancel lost
        if !run.wait_ready(self.admission_timeout) {
            return Err(self.abandon(&run, "cancel"));
        }
        if run.discarded() {
            return Ok(true);
        }
        run.reg.control(Control::Cancel { session_id: run.session_id.clone(), execution_id: run.execution_id.clone() })?;
        Ok(true)
    }

    pub fn dispose(&self) {
        let all: Vec<Arc<Run>> = {
            let mut m = self.runs.lock().unwrap_or_else(|e| e.into_inner());
            m.drain().map(|(_, v)| v).collect()
        };
        for r in all {
            r.st().discarded = true;
            r.admit();
        }
    }

    fn finish(&self, run: &Arc<Run>) {
        {
            let mut s = run.st();
            if !s.completed_written || !s.released.contains(&s.ticket_id) {
                return;
            }
            s.discarded = true;
        }
        {
            let mut m = self.runs.lock().unwrap_or_else(|e| e.into_inner());
            if m.get(&run.task_id).map(|r| Arc::ptr_eq(r, run)).unwrap_or(false) {
                m.remove(&run.task_id);
            }
        }
        run.reg.disposed();
    }
}
