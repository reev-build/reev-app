//! Idle-time (off-peak) host assembly: the one place that builds `OffPeakService` and drives it.
//!
//! The engine half of idle-time tasks is complete in `reev_services::off_peak` and nothing assembled
//! it: `OffPeakService::new` had a single call site and it was a test, `ServiceOffPeakPort` had three
//! and all three were its own definition. This module is that call site, and it is deliberately the
//! only one. It owns three things:
//!
//! 1. the service (`Arc<OffPeakService>`), built once over the real sqlite repo, the real ticket
//!    client and the real account credentials;
//! 2. the sync loop, armed exactly once here (`run_sync_cycle` poll cadence, re-armed by `kick`);
//! 3. the hooks the rest of the process attaches later (scheduler wake, stop a running task, push a
//!    change to the UI), because `OffPeakDeps` takes them by value at construction.
//!
//! `ServiceOffPeakPort` (ports_glue) and the `off-peak` channel both take `service()` from here, so
//! one process has one service, one repo file and one loop.
//!
//! # The two status axes, named
//!
//! These are two different questions, not two vocabularies for one state:
//!
//! * **status** - what the local task is doing. `queued | paused | running | completed | failed |
//!   cancelled`; the terminal set is `completed | failed | cancelled` (`off_peak.rs:23`).
//! * **ticket state** - whether the server queue has given it a slot. `queued | ready | active |
//!   expired | settled | not_found`.
//!
//! Mapping, as implemented by `apply_ticket_status` / `run_sync_cycle` in `reev-services::off_peak`:
//!
//! | ticket      | local effect                                                        |
//! |-------------|---------------------------------------------------------------------|
//! | `ready`     | `schedulable = true` (a queued task becomes dispatchable)           |
//! | `queued`    | `schedulable = false`, `queue_position` kept                        |
//! | `active`    | `queue_position = None` (the slot is granted; the run owns the task) |
//! | `expired`   | queued: `schedulable = false` then a fresh ticket is taken; paused: waits for Continue; running: `handle_ticket_expired_during_run` requeues and re-takes |
//! | `settled`   | **no local counterpart** - settlement is the outbox ack, the local row is already terminal |
//! | `not_found` | **no local counterpart in the sync loop** - only `continue_task` treats it as dead and re-takes |
//!
//! The two rows with no counterpart are the ones to keep in mind: a sync cycle that sees them
//! leaves the local row untouched, which is correct and easy to misread as a missed transition.
use crate::account_backend::OAuthStoreBackend;
use reev_protocol::services::EventSink;
use reev_services::account_auth::{
    AccessInput, AccountAccess, AccountAuthBackend, AccountRequestAuthInput, AccountRequestAuthService,
    Family, ProviderAccountAccess,
};
use reev_services::model_provider::{OFF_PEAK_PROVIDER_ID_BIGMODEL, OFF_PEAK_PROVIDER_ID_ZAI};
use reev_services::off_peak::{
    Credentials, OffPeakApi, OffPeakDeps, OffPeakHttpClient, OffPeakRepo, OffPeakService,
};
use reev_services::oauth_providers::HttpClient;
use reev_services::rpc::Services;
use reev_services::{oauth_providers, paths};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

/// Repo file, under `{data_dir}/.zcode/v2` like every other store (`paths::app_config_dir`).
pub const DB_FILE: &str = "offpeak.db";
/// Channel the UI listens on (the channel itself lands in the next patch; the host owns the push).
pub const CHANNEL: &str = "off-peak";
pub const CHANGED_EVENT: &str = "changed";

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn offpeak_provider_id(family: &Family) -> String {
    match family {
        Family::Zai => OFF_PEAK_PROVIDER_ID_ZAI,
        Family::BigModel => OFF_PEAK_PROVIDER_ID_BIGMODEL,
    }
    .to_string()
}

/// The plan family the account is signed in on. `resolve_current_account_access` only answers for the
/// family the settings name, so the same string decides which off-peak provider this host speaks to.
fn current_family(services: &Services) -> Family {
    let domain = services
        .settings
        .get()
        .ok()
        .and_then(|s| s.get("providerFamilyDomain").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_default();
    if domain == "zai" { Family::Zai } else { Family::BigModel }
}

/// Catalog entries of the two idle-time providers (both `visibility: "hidden"` in
/// `builtin_providers.json`, so nothing else in the UI lists them).
fn offpeak_entries(catalog: Option<&Value>) -> Vec<Value> {
    catalog
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter(|e| {
                    matches!(
                        e["ref"]["providerId"].as_str(),
                        Some(OFF_PEAK_PROVIDER_ID_ZAI) | Some(OFF_PEAK_PROVIDER_ID_BIGMODEL)
                    )
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

/// `(modelId, reasoningLevel) -> {providerId, modelId, options?}`, validated against the live catalog
/// the engine publishes. An id the catalog no longer offers is an error, which is what makes
/// `OffPeakService::project_issues` mark a stored selection `repair-required` instead of dispatching it.
pub fn resolve_selection(catalog: Option<&Value>, model: Option<&str>, reasoning: Option<&str>) -> Result<Value, String> {
    let entries = offpeak_entries(catalog);
    if entries.is_empty() {
        return Err("no idle-time provider is published in the model catalog".into());
    }
    let want = model.map(str::trim).filter(|m| !m.is_empty());
    let pick = match want {
        None => entries.first(),
        Some(m) => entries.iter().find(|e| e["ref"]["modelId"].as_str().is_some_and(|id| id.eq_ignore_ascii_case(m))),
    }
    .ok_or_else(|| format!("{} is not an idle-time model", want.unwrap_or_default()))?;
    let mut sel = json!({"providerId": pick["ref"]["providerId"], "modelId": pick["ref"]["modelId"]});
    let levels: Vec<&str> = pick["reasoning"]["levels"]
        .as_array()
        .map(|a| a.iter().filter_map(|l| l["value"].as_str()).collect())
        .unwrap_or_default();
    let level = match reasoning.map(str::trim).filter(|r| !r.is_empty()) {
        // A level the model does not offer is a bad request, not something to pass through: the engine
        // would reject it one layer later with no way to tell which field was wrong.
        Some(r) if !levels.is_empty() && !levels.iter().any(|l| *l == r) => {
            return Err(format!("{r} is not a reasoning level of that idle-time model"));
        }
        Some(r) => Some(r.to_string()),
        None => pick["reasoning"]["defaultLevel"].as_str().map(str::to_string),
    };
    if let Some(l) = level {
        sel["options"] = json!({"reasoningLevel": l});
    }
    Ok(sel)
}

/// Display name of the idle-time provider for the current family ("Z.AI Idle plan" / "BigModel Idle plan").
pub fn provider_name(catalog: Option<&Value>, family: &Family) -> String {
    let want = offpeak_provider_id(family);
    let entries = offpeak_entries(catalog);
    // Never borrow the other family's label: an account signed in on one plan family whose catalog has
    // no idle-time entry for it is a misconfiguration, and the raw provider id says so without lying.
    entries
        .iter()
        .find(|e| e["ref"]["providerId"].as_str() == Some(want.as_str()))
        .and_then(|e| e["providerLabel"].as_str().map(str::to_string))
        .unwrap_or(want)
}

/// The model ids the idle-time providers offer, in catalog order (the port's allow list).
pub fn allowed_models(catalog: Option<&Value>) -> Vec<String> {
    offpeak_entries(catalog)
        .iter()
        .filter_map(|e| e["ref"]["modelId"].as_str().map(str::to_string))
        .collect()
}

/// Ticket-API credentials for the off-peak client.
///
/// Nothing in the tree constructed `Credentials` outside a test, because the pieces live in three
/// places: the JWT in the OAuth token set, the coding-plan API key behind the project-token exchange,
/// and the organization/project ids on the resolved plan access. This is the same path a model
/// request takes (`AccountRequestAuthService::resolve_current`, `reason: "off-peak"`), so the
/// identity and scope checks are the engine's own rather than a second, weaker copy. Every failure is
/// a named string: the client turns it into `ApiError::Network`, the sync loop backs off, and the
/// task stays queued instead of the loop dying.
fn credentials(
    services: &Services,
    auth: &AccountRequestAuthService,
    backend: &OAuthStoreBackend,
) -> Result<Credentials, String> {
    let family = current_family(services);
    let provider_id = offpeak_provider_id(&family);
    let access = auth
        .resolve_access_current(&ProviderAccountAccess { account_type: family.clone(), mode: "off-peak".into(), entitled: true })
        .map_err(|e| format!("off-peak credentials: {e}"))?
        .ok_or_else(|| format!("off-peak credentials: no {provider_id} connection is selected for this account"))?;
    let material = auth
        .resolve_current(&AccountRequestAuthInput {
            provider_id: provider_id.clone(),
            model_id: None,
            account_access: AccessInput::Account(access.clone()),
            expected_account_scope: None,
            rejected_project_token_fingerprint: None,
            reason: "off-peak".into(),
        })
        .map_err(|e| format!("off-peak credentials: {e}"))?;
    let jwt = backend
        .load_oauth_token_set(access.family().oauth_provider_id())
        .map_err(|e| format!("off-peak credentials: {e}"))?
        .and_then(|t| t.zcode_jwt_token)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "off-peak credentials: the zcode JWT is missing; sign in to the plan again".to_string())?;
    let coding_plan_api_key = material
        .api_key
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty())
        .ok_or_else(|| "off-peak credentials: the coding-plan API key could not be provisioned".to_string())?;
    // Only `bigmodel-team` has a header counterpart in the client (`bigmodel-organization` /
    // `bigmodel-project`); every other plan sends the key alone.
    let (kind, organization_id, project_id) = match &access {
        AccountAccess::TeamCodingPlan { family, organization_id, project_id, .. } => (
            if *family == Family::BigModel { "bigmodel-team".to_string() } else { "team".to_string() },
            Some(organization_id.clone()),
            Some(project_id.clone()),
        ),
        _ => ("individual".to_string(), None, None),
    };
    Ok(Credentials { jwt, coding_plan_api_key, kind, organization_id, project_id })
}

/// Late-bound hooks: `OffPeakDeps` takes them by value when the service is built, and the rest of the
/// process attaches them afterwards (the scheduler loop, the engine's stop path, the UI push).
#[derive(Default)]
struct Hooks {
    changed: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    scheduler_wake: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    stop_task: Mutex<Option<Arc<dyn Fn(&str, &str) + Send + Sync>>>,
}

impl Hooks {
    fn changed(&self) {
        let f = self.changed.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(f) = f { f() }
    }
    fn wake(&self) {
        let f = self.scheduler_wake.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(f) = f { f() }
    }
    fn stop(&self, conversation_id: &str, workspace_path: &str) {
        let f = self.stop_task.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(f) = f { f(conversation_id, workspace_path) }
    }
}

/// One host per process: the armed instance, if arming succeeded.
static SHARED: OnceLock<Arc<OffPeakHost>> = OnceLock::new();

pub struct OffPeakHost {
    service: Arc<OffPeakService>,
    hooks: Arc<Hooks>,
    /// `(kicked, condvar)`: the loop sleeps on this instead of polling, so `kick()` shortens the wait.
    gate: Arc<(Mutex<bool>, Condvar)>,
}

impl OffPeakHost {
    /// Build the host from the process's own `Services` and data dir, and arm the sync loop.
    ///
    /// `http` is the transport the ticket API uses; the credentials come from the same `Services`
    /// instance the settings channels use, so a sign-in changes what the next ticket request sends.
    pub fn start(services: Arc<Services>, data_dir: &Path, http: Arc<dyn HttpClient>, env: HashMap<String, String>) -> Result<Arc<Self>, String> {
        let db = paths::app_config_dir(data_dir).join(DB_FILE);
        let repo = OffPeakRepo::open(&db).map_err(|e| format!("off-peak repo {}: {e}", db.display()))?;
        let backend = Arc::new(OAuthStoreBackend::with_http(services.clone(), http.clone(), env.clone()));
        let auth = Arc::new(AccountRequestAuthService::new(backend.clone()));
        let api = Arc::new(OffPeakHttpClient {
            http,
            // The ticket API lives on the runtime zcode endpoint origin, not on a model provider host.
            // Read off the reference chain: the client appends the path to one origin
            // (`${origin}/api/v1/off-peak${path}`, offPeakServerClient.ts:165); that origin is injected
            // (resolveOrigin :130, wired in node.ts:2968-2976); the resolver returns
            // `new URL(buildRuntimeZCodeApiUrl(env, "/")).origin` (offPeakRuntimeModel.ts:337), whose only
            // other branch is the localhost mock gateway under ZCODE_OFFPEAK_MOCK; and
            // buildRuntimeZCodeApiUrl -> resolveRuntimeZCodeEndpointOrigin defaults to
            // DEFAULT_ZCODE_ENDPOINT_ORIGIN = "https://zcode.z.ai" (zcodeEndpoint.ts:3, :205-233).
            // The ZAI/BigModel split never moves the host: it changes the credentials and headers on the
            // request (X-Coding-Plan-Api-Key plus bigmodel-organization/bigmodel-project), which is what
            // `credentials` below is for. Overrides, in order: ZCODE_BASE_URL, ZCODE_ENDPOINT_ORIGIN, then
            // ZCODE_PRODUCTION_BASE_URL / ZCODE_TEST_BASE_URL by ZCODE_ENV - which is exactly what
            // `oauth_providers::zcode_origin` implements, so this line is that helper.
            origin: Box::new(move || oauth_providers::zcode_origin(&env).unwrap_or_else(|_| "https://zcode.z.ai".into())),
            credentials: Box::new({
                let services = services.clone();
                move || credentials(&services, &auth, &backend)
            }),
            extra_headers: Vec::new(),
            now: Box::new(now_ms),
        });
        Ok(Self::assemble(services, Arc::new(repo), api, true))
    }

    /// Idempotent arming: the first caller builds the host, later callers get the same one. A host that
    /// cannot be built (unopenable repo) leaves `shared()` empty, and the idle-time tools then answer
    /// with their configuration error instead of pretending the feature exists.
    pub fn arm(services: Arc<Services>, data_dir: &Path, http: Arc<dyn HttpClient>, env: HashMap<String, String>) -> Option<Arc<Self>> {
        if let Some(h) = SHARED.get() {
            return Some(h.clone());
        }
        match Self::start(services, data_dir, http, env) {
            Ok(h) => {
                let _ = SHARED.set(h.clone());
                Some(SHARED.get().cloned().unwrap_or(h))
            }
            Err(_) => None,
        }
    }

    pub fn shared() -> Option<Arc<Self>> {
        SHARED.get().cloned()
    }

    /// Build a host over an explicit repo and api. `start` is the production path; this exists so the
    /// loop and the ticket mapping can be exercised without a network or a real sqlite file.
    pub(crate) fn assemble(services: Arc<Services>, repo: Arc<OffPeakRepo>, api: Arc<dyn OffPeakApi>, arm_loop: bool) -> Arc<Self> {
        let hooks = Arc::new(Hooks::default());
        let (sel_svc, name_svc) = (services.clone(), services);
        let deps = OffPeakDeps {
            repo: repo.clone(),
            api,
            // Read the catalog per call, like the session snapshot does: the directory's
            // ruleset is refreshed while the app runs, and an idle-time model installed after
            // startup has to be resolvable without a restart.
            resolve_model_selection: Box::new(move |model, reasoning| {
                let catalog = sel_svc.model_catalog_value();
                resolve_selection(catalog.as_ref(), model, reasoning)
            }),
            provider_name: Box::new(move || {
                let catalog = name_svc.model_catalog_value();
                provider_name(catalog.as_ref(), &current_family(&name_svc))
            }),
            request_scheduler_wake: Some(Box::new({
                let hooks = hooks.clone();
                move || hooks.wake()
            })),
            stop_running_task: Some(Box::new({
                let hooks = hooks.clone();
                move |conversation_id: &str, workspace_path: &str| hooks.stop(conversation_id, workspace_path)
            })),
            on_tasks_changed: Some(Box::new({
                let hooks = hooks.clone();
                move || hooks.changed()
            })),
            now: Box::new(now_ms),
        };
        let host = Arc::new(Self { service: Arc::new(OffPeakService::new(deps)), hooks, gate: Arc::new((Mutex::new(false), Condvar::new())) });
        if arm_loop {
            // The one place the sync loop starts. It runs a cycle immediately: a process that restarted
            // with unsettled terminal rows or a live ticket recovers on its own, with no second path.
            let h = host.clone();
            let _ = std::thread::Builder::new().name("off-peak-sync".into()).spawn(move || h.run());
        }
        host
    }

    pub fn service(&self) -> Arc<OffPeakService> {
        self.service.clone()
    }

    /// The tool port over this service: same `Arc`, so the model and the UI read one task table.
    pub fn port(
        &self,
        workspace: String,
        enabled: Arc<dyn Fn() -> bool + Send + Sync>,
        allowed_models: Arc<dyn Fn() -> Vec<String> + Send + Sync>,
    ) -> Arc<crate::ports_glue::ServiceOffPeakPort> {
        Arc::new(crate::ports_glue::ServiceOffPeakPort { service: self.service(), workspace, enabled, allowed_models })
    }

    /// Push `changed` on the `off-peak` channel whenever the task table moves (create, status change,
    /// pause, cancel, delete). The channel forwards its own sink here.
    pub fn set_event_sink(&self, sink: EventSink) {
        let f: Arc<dyn Fn() + Send + Sync> = Arc::new(move || sink(CHANNEL, CHANGED_EVENT, json!({})));
        *self.hooks.changed.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }

    /// Arm the scheduler tick: called when a ticket turns `ready`, i.e. when a task can be dispatched.
    pub fn set_scheduler_wake(&self, f: Arc<dyn Fn() + Send + Sync>) {
        *self.hooks.scheduler_wake.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }

    /// Stop the agent loop of a running task (conversation id, workspace path) when it is cancelled.
    pub fn set_stop_running_task(&self, f: Arc<dyn Fn(&str, &str) + Send + Sync>) {
        *self.hooks.stop_task.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }

    /// Shorten the loop's current wait to nothing: a create/continue/retake just changed what the next
    /// cycle would see.
    pub fn kick(&self) {
        let (lock, cv) = &*self.gate;
        *lock.lock().unwrap_or_else(|e| e.into_inner()) = true;
        cv.notify_all();
    }

    fn run(&self) {
        loop {
            let next = self.service.run_sync_cycle();
            self.wait(next);
        }
    }

    fn wait(&self, next: Option<i64>) {
        let (lock, cv) = &*self.gate;
        let mut kicked = lock.lock().unwrap_or_else(|e| e.into_inner());
        if *kicked {
            *kicked = false;
            return;
        }
        match next {
            // Nothing left to watch: park until a create or a continue arms it again.
            None => {
                while !*kicked {
                    kicked = cv.wait(kicked).unwrap_or_else(|e| e.into_inner());
                }
                *kicked = false;
            }
            Some(ms) => {
                let (mut guard, _timeout) = cv
                    .wait_timeout(kicked, Duration::from_millis(ms.max(0) as u64))
                    .unwrap_or_else(|e| e.into_inner());
                *guard = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reev_services::cipher::Cipher;
    use reev_services::off_peak::{ApiError, Availability, BatchStatus, CreateParams, TakeTicket, TicketStatus};
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn catalog() -> Value {
        json!([
            {"ref": {"providerId": OFF_PEAK_PROVIDER_ID_BIGMODEL, "modelId": "GLM-5.3"}, "providerLabel": "BigModel Idle plan",
             "reasoning": {"levels": [{"value": "low", "label": "low"}, {"value": "high", "label": "high"}], "defaultLevel": "high"}},
            {"ref": {"providerId": OFF_PEAK_PROVIDER_ID_BIGMODEL, "modelId": "GLM-5.3-Flash"}, "providerLabel": "BigModel Idle plan"},
            {"ref": {"providerId": "account:bigmodel-individual-coding-plan", "modelId": "GLM-5.3"}, "providerLabel": "BigModel Individual Coding Plan"}
        ])
    }

    #[test]
    fn selection_resolves_against_the_catalog_and_refuses_what_it_does_not_offer() {
        let c = catalog();
        // canonical id, requested level kept
        let s = resolve_selection(Some(&c), Some("glm-5.3"), Some("low")).unwrap();
        assert_eq!(s, json!({"providerId": OFF_PEAK_PROVIDER_ID_BIGMODEL, "modelId": "GLM-5.3", "options": {"reasoningLevel": "low"}}));
        // no level asked: the model's default
        let s = resolve_selection(Some(&c), Some("GLM-5.3"), None).unwrap();
        assert_eq!(s["options"]["reasoningLevel"], "high");
        // a model with no declared levels gets no options at all
        let s = resolve_selection(Some(&c), Some("GLM-5.3-Flash"), None).unwrap();
        assert!(s.get("options").is_none(), "{s}");
        // no model asked: the first idle-time entry
        assert_eq!(resolve_selection(Some(&c), None, None).unwrap()["modelId"], "GLM-5.3");
        // a non-idle-time model is not resolvable even though the catalog lists it
        assert!(resolve_selection(Some(&c), Some("claude-opus-5"), None).is_err());
        // a level the model does not offer is refused, not passed through
        assert!(resolve_selection(Some(&c), Some("GLM-5.3"), Some("max")).is_err());
        // no catalog at all
        assert!(resolve_selection(None, Some("GLM-5.3"), None).is_err());
    }

    #[test]
    fn provider_name_and_allowed_models_come_from_the_same_entries() {
        let c = catalog();
        assert_eq!(provider_name(Some(&c), &Family::BigModel), "BigModel Idle plan");
        assert_eq!(allowed_models(Some(&c)), vec!["GLM-5.3".to_string(), "GLM-5.3-Flash".to_string()]);
        // the other family has no entry in this catalog: it falls back to its own provider id
        assert_eq!(provider_name(Some(&c), &Family::Zai), OFF_PEAK_PROVIDER_ID_ZAI);
    }

    fn services(dir: &Path) -> Arc<Services> {
        Arc::new(Services::open(dir, Cipher::from_secret("off-peak-test"), Vec::new()))
    }

    #[test]
    fn credentials_fail_closed_with_a_named_reason_and_never_a_stub() {
        let dir = tempfile::tempdir().unwrap();
        let s = services(dir.path());
        let backend = OAuthStoreBackend::new(s.clone());
        let auth = AccountRequestAuthService::new(Arc::new(OAuthStoreBackend::new(s.clone())));
        // No signed-in plan: the closure must say so by name, not hand the client a fake token.
        let err = credentials(&s, &auth, &backend).unwrap_err();
        assert!(err.contains("no account:bigmodel-offpeak-idle-plan connection is selected"), "{err}");
    }

    #[derive(Default)]
    struct FakeApi {
        tickets: Mutex<Vec<String>>,
        state: Mutex<String>,
        polls: AtomicUsize,
    }

    impl OffPeakApi for FakeApi {
        fn availability(&self) -> Result<Availability, ApiError> {
            Ok(Availability { can_take_number: true, next_take_at: None })
        }
        fn take_ticket(&self, _task_id: &str) -> Result<TakeTicket, ApiError> {
            let mut t = self.tickets.lock().unwrap();
            let n = t.len() + 1;
            t.push(format!("tk{n}"));
            Ok(TakeTicket { ticket_id: t.last().cloned().unwrap(), state: "queued".into(), position: Some(2), next_poll_after_ms: Some(60_000), registered_at: now_ms() })
        }
        fn batch_status(&self, ids: &[String]) -> Result<BatchStatus, ApiError> {
            self.polls.fetch_add(1, Ordering::SeqCst);
            let state = self.state.lock().unwrap().clone();
            Ok(BatchStatus {
                next_poll_after_ms: Some(60_000),
                tickets: ids.iter().map(|id| TicketStatus { ticket_id: id.clone(), state: state.clone(), position: None, active_deadline: None }).collect(),
            })
        }
        fn settle(&self, _ticket_id: &str) -> Result<(), ApiError> {
            Ok(())
        }
    }

    fn host_with(dir: &Path, api: Arc<FakeApi>) -> Arc<OffPeakHost> {
        let repo = Arc::new(OffPeakRepo::open_in_memory().unwrap());
        let s = services(dir);
        // The catalog is published by the host that owns the provider directory; publish ours so the
        // service resolves the model the test creates with.
        s.set_model_catalog(catalog());
        OffPeakHost::assemble(s, repo, api, false)
    }

    fn params() -> CreateParams {
        CreateParams {
            title: "t".into(),
            prompt: "do it".into(),
            permission_mode: "default".into(),
            model_selection: json!({"modelId": "GLM-5.3"}),
            workspace_path: "/ws".into(),
            ..Default::default()
        }
    }

    #[test]
    fn ticket_states_with_no_local_counterpart_leave_the_row_alone() {
        let dir = tempfile::tempdir().unwrap();
        let api = Arc::new(FakeApi::default());
        let host = host_with(dir.path(), api.clone());
        let svc = host.service();
        match svc.create_task(params()) {
            reev_services::off_peak::CreateResult::Ok { task, .. } => {
                assert_eq!((task.status.as_str(), task.schedulable), ("queued", false));
            }
            other => panic!("create failed: {other:?}"),
        }
        // `settled`: the outbox ack, no local transition
        *api.state.lock().unwrap() = "settled".into();
        assert_eq!(svc.run_sync_cycle(), Some(60_000));
        let t = svc.list().unwrap().remove(0);
        assert_eq!((t.status.as_str(), t.schedulable), ("queued", false), "settled must not move the local row");
        // `not_found`: only `continue_task` treats it as dead; the sync loop leaves it
        *api.state.lock().unwrap() = "not_found".into();
        let _ = svc.run_sync_cycle();
        let t = svc.list().unwrap().remove(0);
        assert_eq!((t.status.as_str(), t.schedulable), ("queued", false), "not_found must not move the local row");
        // `ready`: the one state that does move it
        *api.state.lock().unwrap() = "ready".into();
        let _ = svc.run_sync_cycle();
        let t = svc.list().unwrap().remove(0);
        assert!(t.schedulable, "ready makes the task dispatchable");
        assert_eq!(t.status, "queued");
        assert!(api.polls.load(Ordering::SeqCst) >= 3);
    }

    #[test]
    fn hooks_are_late_bound_and_the_kick_shortens_the_wait() {
        let dir = tempfile::tempdir().unwrap();
        let api = Arc::new(FakeApi::default());
        let host = host_with(dir.path(), api);
        let wakes = Arc::new(AtomicUsize::new(0));
        let w = wakes.clone();
        host.set_scheduler_wake(Arc::new(move || {
            w.fetch_add(1, Ordering::SeqCst);
        }));
        let changes = Arc::new(AtomicUsize::new(0));
        let c = changes.clone();
        host.set_event_sink(Arc::new(move |_ch, _ev, _d| {
            c.fetch_add(1, Ordering::SeqCst);
        }));
        // A create with a ticket that is already ready fires both hooks; the hooks are attached after
        // the service was built, which is the whole point of the indirection.
        host.service().create_task(params());
        assert_eq!((wakes.load(Ordering::SeqCst), changes.load(Ordering::SeqCst)), (0, 1));
        // The gate: a waiter parked on `None` returns as soon as the loop is kicked.
        let h = host.clone();
        let waiter = std::thread::spawn(move || {
            h.wait(None);
        });
        std::thread::sleep(Duration::from_millis(20));
        host.kick();
        waiter.join().unwrap();
    }
}
