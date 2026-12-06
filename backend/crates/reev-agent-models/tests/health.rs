//! Health score + score-ordered, turn-sticky failover.
use reev_agent_core::traits::*;
use reev_agent_core::types::*;
use reev_agent_models::health::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

fn board_with_clock() -> (Arc<HealthBoard>, Arc<AtomicI64>) {
    let t = Arc::new(AtomicI64::new(1_000_000));
    let t2 = t.clone();
    (Arc::new(HealthBoard::new().with_clock(move || t2.load(Ordering::SeqCst))), t)
}
fn names(v: &[&str]) -> Vec<String> { v.iter().map(|s| s.to_string()).collect() }

#[test]
fn score_falls_on_failures_and_latency_and_heals_when_idle() {
    let (b, t) = board_with_clock();
    assert_eq!(b.score("new"), 1.0);
    for _ in 0..10 { b.record("a", Outcome::Ok { ttfb_ms: 800 }); }
    assert!(b.score("a") > 0.99);
    for _ in 0..10 { b.record("slow", Outcome::Ok { ttfb_ms: 30_000 }); }
    let slow = b.score("slow");
    assert!(slow < 0.6 && slow > 0.45, "{slow}");
    for _ in 0..6 { b.record("bad", Outcome::Failed); }
    let bad = b.score("bad");
    assert!(bad < 0.3, "{bad}");
    b.record("busy", Outcome::RateLimited);
    assert!(b.score("busy") > b.score("bad") && b.score("busy") < 1.0);
    t.fetch_add(3_600_000, Ordering::SeqCst); // an hour idle: six half-lives
    assert!(b.score("bad") > 0.95, "stale failures heal");
    assert!(b.snapshot().iter().any(|v| v["providerId"] == "bad" && v["samples"] == 6));
}

#[test]
fn rank_prefers_healthy_providers_but_keeps_user_order_on_ties() {
    let (b, _) = board_with_clock();
    let c = names(&["p1/m", "p2/m", "p3/m"]);
    assert_eq!(b.rank(&c), c);
    for _ in 0..4 { b.record("p1", Outcome::Failed); }
    assert_eq!(b.rank(&c), names(&["p2/m", "p3/m", "p1/m"]));
    b.record("p2", Outcome::Ok { ttfb_ms: 1000 });
    assert_eq!(b.rank(&c)[0], "p2/m", "tiny differences do not reshuffle");
}

struct Fake { fail: Mutex<HashMap<String, ModelError>>, calls: Mutex<Vec<String>>, partial: Mutex<Option<String>> }
impl Fake { fn new() -> Arc<Self> { Arc::new(Self { fail: Default::default(), calls: Default::default(), partial: Default::default() }) } }
impl ModelClient for Fake {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, req: &ModelRequest, _c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        let m = req.model.clone().unwrap();
        self.calls.lock().unwrap().push(m.clone());
        if self.partial.lock().unwrap().as_deref() == Some(m.as_str()) { emit(ModelEvent::Text("half".into())); return Err(ModelError { kind: "stream".into(), message: "cut".into(), retryable: true }); }
        if let Some(e) = self.fail.lock().unwrap().get(&m) { return Err(e.clone()); }
        emit(ModelEvent::Text(format!("from {m}")));
        Ok(StopReason::EndTurn)
    }
}
fn err(kind: &str) -> ModelError { ModelError { kind: kind.into(), message: kind.into(), retryable: true } }
fn req(text: &str, extra: usize) -> ModelRequest {
    let mut messages = vec![Message::user(text, None)];
    for _ in 0..extra {
        let mut a = Message::user("x", None); a.role = Role::Assistant; messages.push(a);
        let mut t = Message::user("r", None); t.role = Role::Tool; messages.push(t);
    }
    ModelRequest { session_id: None, model: None, model_selection: None, thought_level: None, system: None, messages: messages.into(), tools: vec![] }
}
fn run(c: &dyn ModelClient, r: &ModelRequest) -> (Result<StopReason, ModelError>, String) {
    let mut out = String::new();
    let res = c.stream(r, &Cancel::default(), &mut |e| if let ModelEvent::Text(t) = e { out += &t });
    (res, out)
}

#[test]
fn fails_over_on_provider_errors_only_before_output_and_records_scores() {
    let f = Fake::new();
    let (b, _) = board_with_clock();
    let scored: Arc<dyn ModelClient> = Arc::new(ScoredClient::new(f.clone(), b.clone()));
    let fo = FailoverClient::new(scored, names(&["p1/m", "p2/m"]), b.clone());
    let moves = Arc::new(Mutex::new(vec![]));
    let m2 = moves.clone();
    fo.on_failover(move |a, b, k| m2.lock().unwrap().push(format!("{a}->{b}:{k}")));
    f.fail.lock().unwrap().insert("p1/m".into(), err("unavailable"));
    let (r, out) = run(&fo, &req("hello", 0));
    assert!(r.is_ok() && out == "from p2/m");
    assert_eq!(moves.lock().unwrap().as_slice(), ["p1/m->p2/m:unavailable"]);
    assert!(b.score("p1") < 1.0, "failure recorded");
    // a request-class error is not failed over and not scored
    f.fail.lock().unwrap().clear();
    f.fail.lock().unwrap().insert("p2/m".into(), err("auth"));
    let before = b.score("p2");
    let (r, _) = run(&fo, &req("another", 0));
    assert_eq!(r.unwrap_err().kind, "auth");
    assert_eq!(b.score("p2"), before);
    // output already streamed: never replayed on another provider
    f.fail.lock().unwrap().clear();
    *f.partial.lock().unwrap() = Some("p2/m".into());
    f.calls.lock().unwrap().clear();
    let (r, out) = run(&fo, &req("third", 0));
    assert_eq!(r.unwrap_err().kind, "stream");
    assert_eq!(out, "half");
    assert_eq!(f.calls.lock().unwrap().as_slice(), ["p2/m"]);
}

#[test]
fn the_choice_is_sticky_within_a_user_turn_and_reranked_on_the_next() {
    let f = Fake::new();
    let (b, _) = board_with_clock();
    let fo = FailoverClient::new(Arc::new(ScoredClient::new(f.clone(), b.clone())), names(&["p1/m", "p2/m"]), b.clone());
    f.fail.lock().unwrap().insert("p1/m".into(), err("timeout"));
    let _ = run(&fo, &req("task", 0)); // p1 fails, p2 answers and becomes the turn's model
    f.fail.lock().unwrap().clear(); // p1 recovers mid-turn
    f.calls.lock().unwrap().clear();
    let (_, out) = run(&fo, &req("task", 1)); // same user turn, tool-loop step
    assert_eq!(out, "from p2/m", "no cache-breaking flip inside the turn");
    for _ in 0..30 { b.record("p1", Outcome::Ok { ttfb_ms: 500 }); } // p1 proves healthy again
    for _ in 0..8 { b.record("p2", Outcome::Failed); }
    let (_, out) = run(&fo, &req("new question", 0));
    assert_eq!(out, "from p1/m", "next turn re-ranks by score");
}

#[test]
fn all_unhealthy_still_tries_everything_in_score_order_and_reports_the_last_error() {
    let f = Fake::new();
    let (b, _) = board_with_clock();
    for _ in 0..8 { b.record("p1", Outcome::Failed); b.record("p2", Outcome::Failed); }
    let fo = FailoverClient::new(Arc::new(ScoredClient::new(f.clone(), b.clone())), names(&["p1/m", "p2/m"]), b.clone());
    f.fail.lock().unwrap().insert("p1/m".into(), err("network"));
    f.fail.lock().unwrap().insert("p2/m".into(), err("unavailable"));
    let (r, _) = run(&fo, &req("x", 0));
    assert_eq!(r.unwrap_err().kind, "unavailable");
    assert_eq!(f.calls.lock().unwrap().len(), 2);
}
