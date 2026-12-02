#![allow(clippy::type_complexity)]
use reev_services::off_peak::*;
use reev_services::oauth_providers::{HttpClient, HttpRequest, HttpResponse};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct FakeApi {
    state: Mutex<String>,
    fail_take: Mutex<Option<ApiError>>,
    statuses: Mutex<Vec<TicketStatus>>,
    settled: Mutex<Vec<String>>,
    settle_err: Mutex<Option<ApiError>>,
    takes: AtomicUsize,
}
impl OffPeakApi for FakeApi {
    fn availability(&self) -> Result<Availability, ApiError> { Ok(Availability { can_take_number: true, next_take_at: None }) }
    fn take_ticket(&self, _t: &str) -> Result<TakeTicket, ApiError> {
        if let Some(e) = self.fail_take.lock().unwrap().clone() { return Err(e); }
        let n = self.takes.fetch_add(1, Ordering::SeqCst) + 1;
        Ok(TakeTicket { ticket_id: format!("tk{n}"), state: self.state.lock().unwrap().clone(), position: Some(3), next_poll_after_ms: Some(20_000), registered_at: 1000 })
    }
    fn batch_status(&self, ids: &[String]) -> Result<BatchStatus, ApiError> {
        let s = self.statuses.lock().unwrap().iter().filter(|t| ids.contains(&t.ticket_id)).cloned().collect();
        Ok(BatchStatus { next_poll_after_ms: Some(1000), tickets: s })
    }
    fn settle(&self, id: &str) -> Result<(), ApiError> {
        if let Some(e) = self.settle_err.lock().unwrap().clone() { return Err(e); }
        self.settled.lock().unwrap().push(id.into()); Ok(())
    }
}

fn svc(api: Arc<FakeApi>) -> (OffPeakService, Arc<AtomicI64>, Arc<AtomicUsize>) {
    let clock = Arc::new(AtomicI64::new(10_000));
    let wakes = Arc::new(AtomicUsize::new(0));
    let (c2, w2) = (clock.clone(), wakes.clone());
    *api.state.lock().unwrap() = "queued".into();
    let s = OffPeakService::new(OffPeakDeps {
        repo: Arc::new(OffPeakRepo::open_in_memory().unwrap()),
        api,
        resolve_model_selection: Box::new(|m, r| match m { Some("glm-5") | None => Ok(json!({"providerId": PROVIDER_ZAI, "modelId": "glm-5", "options": {"reasoningLevel": r.unwrap_or("high")}})), _ => Err("nope".into()) }),
        provider_name: Box::new(|| "api.z.ai".into()),
        request_scheduler_wake: Some(Box::new(move || { w2.fetch_add(1, Ordering::SeqCst); })),
        stop_running_task: None,
        on_tasks_changed: None,
        now: Box::new(move || c2.load(Ordering::SeqCst)),
    });
    (s, clock, wakes)
}
fn params(session: Option<&str>) -> CreateParams {
    CreateParams { title: "t".into(), prompt: "do it".into(), permission_mode: "default".into(), model_selection: json!({"modelId": "glm-5"}), workspace_path: "/ws".into(), bound_session_id: session.map(String::from), ..Default::default() }
}
fn ok(r: CreateResult) -> OffPeakTask { match r { CreateResult::Ok { task, .. } => task, e => panic!("{e:?}") } }

#[test]
fn create_takes_ticket_then_persists_and_classifies_failures() {
    let api = Arc::new(FakeApi::default());
    let (s, _c, wakes) = svc(api.clone());
    let t = ok(s.create_task(params(None)));
    assert_eq!((t.status.as_str(), t.server_ticket_id.as_deref(), t.queue_position, t.schedulable), ("queued", Some("tk1"), Some(3), false));
    assert_eq!(t.model_selection.as_ref().unwrap()["providerId"], PROVIDER_ZAI);
    assert_eq!(wakes.load(Ordering::SeqCst), 0);
    // ready on take => schedulable + scheduler wake
    *api.state.lock().unwrap() = "ready".into();
    assert!(ok(s.create_task(params(None))).schedulable);
    assert_eq!(wakes.load(Ordering::SeqCst), 1);
    // validation: nothing is taken
    let before = api.takes.load(Ordering::SeqCst);
    let mut bad = params(None); bad.prompt = "  ".into();
    assert!(matches!(s.create_task(bad), CreateResult::Err { error_category, .. } if error_category == "client_validation"));
    let mut bad = params(None); bad.model_selection = json!({"modelId": "gpt"});
    assert!(matches!(s.create_task(bad), CreateResult::Err { .. }));
    assert_eq!(api.takes.load(Ordering::SeqCst), before);
    // server rejections
    let srv = |code| ApiError::Server(ServerError { message: "x".into(), http_status: 400, biz_code: Some(code), next_take_at: None, request_id: None });
    *api.fail_take.lock().unwrap() = Some(srv(3103));
    assert!(matches!(s.create_task(params(None)), CreateResult::Err { error_category, error_code, failure_stage, .. } if error_category == "quota_3103" && error_code == "3103" && failure_stage == "ticket_request"));
    *api.fail_take.lock().unwrap() = Some(srv(3101));
    assert!(matches!(s.create_task(params(None)), CreateResult::Err { error_category, .. } if error_category == "eligibility_3101"));
    *api.fail_take.lock().unwrap() = Some(ApiError::Network("boom secret".into()));
    let r = s.create_task(params(None));
    assert!(matches!(&r, CreateResult::Err { error_category, .. } if error_category == "network"));
    assert!(!r.to_json().to_string().contains("secret"), "raw errors never leave");
    assert_eq!(s.repo().count_non_terminal().unwrap(), 2, "failed takes persist nothing");
}

#[test]
fn bound_session_allows_one_active_task() {
    let (s, _c, _w) = svc(Arc::new(FakeApi::default()));
    let t = ok(s.create_task(params(Some("sess1"))));
    assert_eq!(t.session_id.as_deref(), Some("sess1"));
    assert!(matches!(s.create_task(params(Some("sess1"))), CreateResult::Err { error_code, .. } if error_code == "session_bound"));
    s.cancel_task(&t.off_peak_task_id).unwrap();
    assert!(matches!(s.create_task(params(Some("sess1"))), CreateResult::Ok { .. }), "free again after terminal");
}

#[test]
fn state_machine_and_claims() {
    let api = Arc::new(FakeApi::default());
    let (s, c, _w) = svc(api.clone());
    *api.state.lock().unwrap() = "ready".into();
    let a = ok(s.create_task(params(None)));
    c.fetch_add(10, Ordering::SeqCst);
    let b = ok(s.create_task(params(None)));
    let r = s.repo();
    let claimed = r.claim_due(20_000).unwrap();
    assert_eq!(claimed.iter().map(|t| t.off_peak_task_id.clone()).collect::<Vec<_>>(), vec![a.off_peak_task_id.clone(), b.off_peak_task_id.clone()], "FIFO");
    assert!(r.claim_due(20_001).unwrap().is_empty(), "single flight");
    assert!(s.pause_task(&a.off_peak_task_id).unwrap().is_none(), "claimed task cannot pause");
    // stale claim reclaimed
    assert_eq!(r.claim_due(20_000 + CLAIM_STALE_MS + 1).unwrap().len(), 2);
    let run = r.mark_running(&a.off_peak_task_id, 30_000, Some("conv"), Some("sess"), None).unwrap().unwrap();
    assert_eq!((run.status.as_str(), run.started_at, run.conversation_id.as_deref()), ("running", Some(30_000), Some("conv")));
    assert!(r.mark_running(&a.off_peak_task_id, 31_000, None, None, None).unwrap().is_none(), "only queued -> running");
    // terminal is final
    let done = r.mark_terminal(&a.off_peak_task_id, "completed", 40_000, None, Some(4), None).unwrap().unwrap();
    assert_eq!((done.status.as_str(), done.files_changed, done.schedulable), ("completed", Some(4), false));
    assert!(r.mark_terminal(&a.off_peak_task_id, "failed", 41_000, Some("late"), None, None).unwrap().is_none());
    assert_eq!(s.cancel_task(&a.off_peak_task_id).unwrap().unwrap().status, "completed");
    // history hide only after it started
    assert!(s.delete_history(&a.off_peak_task_id).unwrap().unwrap().history_deleted_at.is_some());
    assert!(s.delete_history(&b.off_peak_task_id).unwrap().unwrap().history_deleted_at.is_none());
    // startup recovery requeues running
    r.mark_running(&b.off_peak_task_id, 50_000, None, Some("sB"), None).unwrap();
    assert_eq!(r.recover_interrupted(60_000).unwrap(), 1);
    let rb = r.get(&b.off_peak_task_id).unwrap().unwrap();
    assert_eq!((rb.status.as_str(), rb.session_id.as_deref(), rb.started_at), ("queued", Some("sB"), Some(50_000)));
}

#[test]
fn edit_rules_and_model_issue_projection() {
    let (s, _c, _w) = svc(Arc::new(FakeApi::default()));
    let t = ok(s.create_task(params(None)));
    let id = &t.off_peak_task_id;
    let u = s.update_task(id, UpdateParams { title: Some("new".into()), ..Default::default() }).unwrap().unwrap();
    assert_eq!(u.title, "new");
    assert!(s.update_task(id, UpdateParams { model_selection: Some(Value::Null), ..Default::default() }).unwrap().is_none(), "no clearing the model");
    assert!(s.update_task(id, UpdateParams { model_selection: Some(json!({"modelId": "gpt"})), ..Default::default() }).unwrap().is_none(), "must resolve");
    s.pause_task(id).unwrap();
    assert!(s.update_task(id, UpdateParams { prompt: Some("p2".into()), ..Default::default() }).unwrap().is_some(), "paused is editable");
    s.continue_task(id).unwrap();
    s.repo().mark_running(id, 1, None, None, None).unwrap();
    assert!(s.update_task(id, UpdateParams { prompt: Some("p3".into()), ..Default::default() }).unwrap().is_none(), "running is locked");
    // invalidated selection: surfaced as repair-required, never schedulable
    let t2 = ok(s.create_task(params(None)));
    s.repo().invalidate_model_selection(&t2.off_peak_task_id, 5).unwrap();
    let got = s.get(&t2.off_peak_task_id).unwrap().unwrap();
    assert!(got.model_selection.is_none() && got.model_selection_issue.is_some() && !got.schedulable);
}

#[test]
fn sync_cycle_promotes_retakes_and_settles() {
    let api = Arc::new(FakeApi::default());
    let (s, _c, wakes) = svc(api.clone());
    let t = ok(s.create_task(params(None)));
    let id = t.off_peak_task_id.clone();
    // queued -> ready: becomes schedulable and wakes the scheduler; delay from the server
    *api.statuses.lock().unwrap() = vec![TicketStatus { ticket_id: "tk1".into(), state: "ready".into(), position: None, active_deadline: None }];
    assert_eq!(s.run_sync_cycle(), Some(SYNC_MIN_INTERVAL_MS), "server delay clamped to the minimum");
    assert!(s.repo().get(&id).unwrap().unwrap().schedulable);
    assert_eq!(wakes.load(Ordering::SeqCst), 1);
    // expired queued ticket: re-taken under the same task id
    *api.statuses.lock().unwrap() = vec![TicketStatus { ticket_id: "tk1".into(), state: "expired".into(), position: None, active_deadline: None }];
    s.run_sync_cycle();
    let after = s.repo().get(&id).unwrap().unwrap();
    assert_eq!(after.server_ticket_id.as_deref(), Some("tk2"));
    assert!(!after.schedulable);
    // paused task with an expired ticket waits for a manual Continue
    s.pause_task(&id).unwrap();
    *api.statuses.lock().unwrap() = vec![TicketStatus { ticket_id: "tk2".into(), state: "expired".into(), position: None, active_deadline: None }];
    s.run_sync_cycle();
    assert_eq!(s.repo().get(&id).unwrap().unwrap().server_ticket_id.as_deref(), Some("tk2"));
    s.continue_task(&id).unwrap();
    assert_eq!(s.repo().get(&id).unwrap().unwrap().server_ticket_id.as_deref(), Some("tk3"), "dead ticket re-taken on Continue");
    // cancel -> settle ack; transient settle failure stays in the outbox and is retried
    *api.settle_err.lock().unwrap() = Some(ApiError::Network("down".into()));
    s.cancel_task(&id).unwrap();
    assert!(s.repo().get(&id).unwrap().unwrap().settled_at.is_none());
    *api.settle_err.lock().unwrap() = None;
    s.run_sync_cycle();
    assert!(s.repo().get(&id).unwrap().unwrap().settled_at.is_some());
    assert_eq!(api.settled.lock().unwrap().as_slice(), ["tk3"]);
    // nothing left to watch: loop stops
    assert_eq!(s.run_sync_cycle(), None);
}

#[test]
fn ticket_expiry_mid_run_requeues_with_new_ticket() {
    let api = Arc::new(FakeApi::default());
    let (s, _c, _w) = svc(api.clone());
    let t = ok(s.create_task(params(Some("sess"))));
    s.repo().mark_running(&t.off_peak_task_id, 1, Some("c"), None, None).unwrap();
    s.handle_ticket_expired_during_run(&t.off_peak_task_id).unwrap();
    let r = s.repo().get(&t.off_peak_task_id).unwrap().unwrap();
    assert_eq!((r.status.as_str(), r.server_ticket_id.as_deref(), r.session_id.as_deref()), ("queued", Some("tk2"), Some("sess")));
    assert!(is_ticket_expired_error("x off-peak-ticket-expired y"));
}

struct Http { last: Mutex<Vec<(String, Vec<(String, String)>, Option<String>)>>, reply: Mutex<(u16, String)> }
impl HttpClient for Http {
    fn send(&self, r: HttpRequest) -> Result<HttpResponse, String> {
        self.last.lock().unwrap().push((r.url, r.headers, r.body));
        let (s, b) = self.reply.lock().unwrap().clone();
        Ok(HttpResponse { status: s, body: b })
    }
}
fn client(h: Arc<Http>, kind: &str) -> OffPeakHttpClient {
    let kind = kind.to_string();
    OffPeakHttpClient { http: h, origin: Box::new(|| "https://api.example".into()), credentials: Box::new(move || Ok(Credentials { jwt: "JWT".into(), coding_plan_api_key: "KEY".into(), kind: kind.clone(), organization_id: Some("org".into()), project_id: Some("prj".into()) })), extra_headers: vec![], now: Box::new(|| 777) }
}

#[test]
fn http_client_wire_contract() {
    let h = Arc::new(Http { last: Mutex::new(vec![]), reply: Mutex::new((200, json!({"code": 0, "data": {"ticket_id": "T1", "state": "queued", "position": null, "next_poll_after": 2.5}}).to_string())) });
    let c = client(h.clone(), "bigmodel-team");
    let t = c.take_ticket("task-1").unwrap();
    assert_eq!((t.ticket_id.as_str(), t.position, t.next_poll_after_ms, t.registered_at), ("T1", None, Some(2500), 777), "envelope unwrapped, seconds -> ms");
    let (url, headers, body) = h.last.lock().unwrap()[0].clone();
    assert_eq!(url, "https://api.example/api/v1/off-peak/ticket");
    assert_eq!(serde_json::from_str::<Value>(&body.unwrap()).unwrap(), json!({"task_id": "task-1"}));
    let hv = |k: &str| headers.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    assert_eq!((hv("authorization").as_deref(), hv("x-coding-plan-api-key").as_deref(), hv("bigmodel-organization").as_deref(), hv("bigmodel-project").as_deref()), (Some("Bearer JWT"), Some("KEY"), Some("org"), Some("prj")));
    // non-team: no identity headers
    let c2 = client(h.clone(), "zai-personal");
    c2.take_ticket("x").unwrap();
    assert!(h.last.lock().unwrap()[1].1.iter().all(|(k, _)| !k.starts_with("bigmodel-")));
    // availability contract: false without next_take_at is a failed query
    *h.reply.lock().unwrap() = (200, json!({"can_take_number": false}).to_string());
    assert!(matches!(c.availability(), Err(ApiError::InvalidResponse(_))));
    *h.reply.lock().unwrap() = (200, json!({"can_take_number": false, "next_take_at": 99}).to_string());
    assert_eq!(c.availability().unwrap(), Availability { can_take_number: false, next_take_at: Some(99) });
    // typed business error with next_take_at nested under data
    *h.reply.lock().unwrap() = (429, json!({"code": 3103, "msg": "quota", "data": {"next_take_at": 5}}).to_string());
    match c.take_ticket("x") { Err(ApiError::Server(e)) => assert_eq!((e.http_status, e.biz_code, e.next_take_at), (429, Some(3103), Some(5))), o => panic!("{o:?}") }
    // batch status + settle path encoding
    *h.reply.lock().unwrap() = (200, json!({"next_poll_after": 3, "tickets": [{"ticket_id": "A", "state": "ready", "position": null}]}).to_string());
    let b = c.batch_status(&["A".into()]).unwrap();
    assert_eq!((b.next_poll_after_ms, b.tickets[0].state.as_str()), (Some(3000), "ready"));
    *h.reply.lock().unwrap() = (200, "{}".into());
    c.settle("a/b c").unwrap();
    assert!(h.last.lock().unwrap().last().unwrap().0.ends_with("/ticket/a%2Fb%20c/settle"));
}
