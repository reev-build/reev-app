use reev_agent_core::offpeak::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
struct D {
    log: Mutex<Vec<String>>,
}
impl Deps for D {
    fn renew(&self, t: &str, cur: &dyn Fn() -> bool) -> Res<()> {
        self.log.lock().unwrap().push(format!("renew:{t}:{}", cur()));
        Ok(())
    }
    fn takeover(&self, t: &str) -> Res<()> {
        self.log.lock().unwrap().push(format!("takeover:{t}"));
        Ok(())
    }
    fn release(&self, t: &str) -> Res<()> {
        self.log.lock().unwrap().push(format!("release:{t}"));
        Ok(())
    }
}
struct R {
    accept: Mutex<Vec<Res<bool>>>,
    log: Mutex<Vec<String>>,
}
impl R {
    fn new(a: Vec<Res<bool>>) -> Arc<Self> {
        Arc::new(R { accept: Mutex::new(a), log: Mutex::default() })
    }
}
impl Registration for R {
    fn control(&self, c: Control) -> Res<ControlResult> {
        self.log.lock().unwrap().push(match &c {
            Control::ReplaceTicket { ticket_id, renewal_id, .. } => format!("replace:{ticket_id}:{renewal_id}"),
            Control::Cancel { .. } => "cancel".into(),
        });
        let mut a = self.accept.lock().unwrap();
        let r = if a.is_empty() { Ok(true) } else { a.remove(0) };
        r.map(|accepted| ControlResult { accepted })
    }
    fn complete(&self, o: &Value) -> Res<()> {
        self.log.lock().unwrap().push(format!("complete:{o}"));
        Ok(())
    }
    fn disposed(&self) {
        self.log.lock().unwrap().push("disposed".into());
    }
}

fn setup(a: Vec<Res<bool>>) -> (OffPeakResidentExecutions, Arc<D>, Arc<R>, Handle) {
    let d = Arc::new(D::default());
    let r = R::new(a);
    let x = OffPeakResidentExecutions::new(d.clone());
    let h = x.register(RegisterInput { off_peak_task_id: "t".into(), execution_id: "e".into(), session_id: "s".into(), ticket_id: "T0".into(), reg: r.clone() }).unwrap();
    (x, d, r, h)
}
fn ev(k: Lifecycle) -> Event {
    Event { off_peak_task_id: "t".into(), execution_id: "e".into(), session_id: "s".into(), kind: k }
}
fn logs(d: &D) -> Vec<String> {
    d.log.lock().unwrap().clone()
}

#[test]
fn double_register_rejected_until_terminal_or_disposed() {
    let (x, _, r, h) = setup(vec![]);
    let again = || x.register(RegisterInput { off_peak_task_id: "t".into(), execution_id: "e2".into(), session_id: "s".into(), ticket_id: "T9".into(), reg: r.clone() });
    assert_eq!(again().err().unwrap(), "off_peak_execution_already_registered");
    h.dispose();
    assert!(!x.has("t"));
    assert!(again().is_ok());
}

#[test]
fn events_wait_for_admission_and_ignore_other_executions() {
    let (x, d, _, h) = setup(vec![]);
    let x2 = x.clone();
    let t = std::thread::spawn(move || x2.handle(ev(Lifecycle::TicketNeeded { renewal_id: 1 })));
    std::thread::sleep(Duration::from_millis(60));
    assert!(logs(&d).is_empty(), "blocked until admitted");
    h.admitted();
    t.join().unwrap().unwrap();
    assert_eq!(logs(&d), ["renew:t:true"]);
    let mut other = ev(Lifecycle::UserTakeover);
    other.execution_id = "zzz".into();
    x.handle(other).unwrap();
    assert!(!x.is_user_owned("t"));
}

#[test]
fn renewal_id_must_increase() {
    let (x, d, _, h) = setup(vec![]);
    h.admitted();
    x.handle(ev(Lifecycle::TicketNeeded { renewal_id: 2 })).unwrap();
    x.handle(ev(Lifecycle::TicketNeeded { renewal_id: 2 })).unwrap();
    x.handle(ev(Lifecycle::TicketNeeded { renewal_id: 1 })).unwrap();
    assert_eq!(logs(&d).len(), 1);
}

#[test]
fn ticket_delivery_accepted_clears_renewal_and_rejected_requeues() {
    let (x, d, r, h) = setup(vec![Ok(true), Ok(false)]);
    h.admitted();
    x.handle(ev(Lifecycle::TicketNeeded { renewal_id: 1 })).unwrap();
    assert_eq!(x.deliver_ticket("t", "T1", &json!({"a": 1})).unwrap(), Some("s".into()));
    assert_eq!(r.log.lock().unwrap()[0], "replace:T1:1");
    // renewal consumed: a stray ticket is released, not sent
    x.deliver_ticket("t", "T2", &json!({})).unwrap();
    assert_eq!(logs(&d).last().unwrap(), "release:T2");
    // rejected: old ticket restored, new one released, renew asked again, error surfaced
    x.handle(ev(Lifecycle::TicketNeeded { renewal_id: 2 })).unwrap();
    let e = x.deliver_ticket("t", "T3", &json!({})).err().unwrap();
    assert_eq!(e, "off_peak_ticket_handoff_rejected");
    let l = logs(&d);
    assert!(l.contains(&"release:T3".to_string()));
    assert_eq!(l.iter().filter(|s| s.starts_with("renew:")).count(), 3);
}

#[test]
fn rpc_error_keeps_ticket_and_blocks_requeue_until_retry() {
    let (x, d, r, h) = setup(vec![Err("net".into()), Ok(true)]);
    h.admitted();
    x.handle(ev(Lifecycle::TicketNeeded { renewal_id: 1 })).unwrap();
    assert_eq!(x.deliver_ticket("t", "T1", &json!({})).err().unwrap(), "net");
    let g = x.retake_guard("t");
    assert!(!g(), "pending delivery forbids re-queueing");
    x.retry_pending_tickets().unwrap();
    assert_eq!(r.log.lock().unwrap().iter().filter(|s| *s == "replace:T1:1").count(), 2, "same control resent");
    assert!(!logs(&d).iter().any(|s| s == "release:T1"));
    assert!(x.retake_guard("t")() == false, "renewal consumed -> no renewal id");
}

#[test]
fn completed_plus_release_of_current_ticket_closes_the_run() {
    let (x, d, r, h) = setup(vec![]);
    h.admitted();
    x.handle(ev(Lifecycle::Completed { outcome: json!({"ok": true}) })).unwrap();
    assert!(x.has("t"), "still waiting for the ticket release");
    x.handle(ev(Lifecycle::TicketReleased { ticket_id: "other".into() })).unwrap();
    assert!(x.has("t"));
    x.handle(ev(Lifecycle::TicketReleased { ticket_id: "T0".into() })).unwrap();
    assert!(!x.has("t"));
    let l = r.log.lock().unwrap().clone();
    assert_eq!(l, ["complete:{\"ok\":true}", "disposed"]);
    assert!(logs(&d).contains(&"release:T0".to_string()));
    // a second completed is ignored
    x.handle(ev(Lifecycle::Completed { outcome: json!(1) })).unwrap();
}

#[test]
fn user_takeover_and_cancel() {
    let (x, d, r, h) = setup(vec![]);
    let x2 = x.clone();
    let t = std::thread::spawn(move || x2.cancel("t"));
    std::thread::sleep(Duration::from_millis(60));
    assert!(x.is_user_owned("t"), "ownership flips immediately");
    assert!(r.log.lock().unwrap().is_empty(), "control waits for admission");
    h.admitted();
    assert!(t.join().unwrap().unwrap());
    assert_eq!(r.log.lock().unwrap()[0], "cancel");
    x.handle(ev(Lifecycle::UserTakeover)).unwrap();
    assert_eq!(logs(&d), ["takeover:t"]);
    assert!(!x.cancel("nope").unwrap());
    x.handle(ev(Lifecycle::TicketNeeded { renewal_id: 5 })).unwrap();
    assert_eq!(logs(&d), ["takeover:t"], "user-owned runs never renew");
}

#[test]
fn dispose_all_unblocks_waiters_and_clears() {
    let (x, d, _, _h) = setup(vec![]);
    let x2 = x.clone();
    let t = std::thread::spawn(move || x2.handle(ev(Lifecycle::TicketNeeded { renewal_id: 1 })));
    std::thread::sleep(Duration::from_millis(40));
    x.dispose();
    t.join().unwrap().unwrap();
    assert!(!x.has("t"));
    assert!(logs(&d).is_empty());
}

/// The defect this pins: a run registered and then never admitted used to park the event path and the
/// ticket path forever - no error, no log, no progress, which reads as work in progress. Both paths must
/// fail with a named fault inside the deadline, and a later `admitted()` must not resurrect the run.
#[test]
fn a_registered_but_never_admitted_run_fails_instead_of_parking() {
    let d = Arc::new(D::default());
    let r = R::new(vec![]);
    let x = OffPeakResidentExecutions::new(d.clone()).with_admission_timeout(Duration::from_millis(50));
    let h = x.register(RegisterInput {
        off_peak_task_id: "t".into(),
        execution_id: "e".into(),
        session_id: "s".into(),
        ticket_id: "T0".into(),
        reg: r.clone(),
    })
    .unwrap();
    // never admitted: the event path gives up with a named fault rather than waiting forever
    let t0 = std::time::Instant::now();
    let e = x.handle(ev(Lifecycle::TicketNeeded { renewal_id: 1 })).unwrap_err();
    assert!(e.starts_with("fault.offpeak.admissionTimeout:"), "{e}");
    assert!(e.contains("event"), "the fault names the path it happened on: {e}");
    assert!(t0.elapsed() < Duration::from_secs(5), "it must return, not park: {:?}", t0.elapsed());
    // the run is abandoned, so the ticket path does not wait on it again and a late admit cannot revive it
    assert!(!x.has("t"), "an abandoned run leaves the map");
    let t0 = std::time::Instant::now();
    assert!(x.deliver_ticket("t", "T1", &json!({})).unwrap().is_none(), "the run is gone, so nothing to deliver");
    assert!(t0.elapsed() < Duration::from_secs(5));
    h.admitted();
    assert!(x.handle(ev(Lifecycle::TicketNeeded { renewal_id: 2 })).is_ok(), "a later event for the abandoned run is a no-op, not a panic");
    assert!(!d.log.lock().unwrap().iter().any(|l| l.starts_with("renew:")), "an abandoned run must not renew: {:?}", d.log.lock().unwrap());
}
