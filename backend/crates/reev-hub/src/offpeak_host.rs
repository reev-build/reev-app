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
    Credentials, OffPeakApi, OffPeakDeps, OffPeakHttpClient, OffPeakRepo, OffPeakService, OffPeakTask,
};
use reev_services::oauth_providers::HttpClient;
use reev_services::rpc::Services;
use reev_services::{oauth_providers, paths};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

/// Repo file, under `{data_dir}/.zcode/v2` like every other store (`paths::app_config_dir`).
pub const DB_FILE: &str = "offpeak.db";
/// How long the dispatch loop waits between passes. Short enough that a task turning `ready` is picked up
/// while the user is still looking at it, long enough that an idle device is not spinning.
pub const DISPATCH_INTERVAL_MS: u64 = 2_000;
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

/// What a runner reports once it has started a task's work: the session the turn now lives in.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Started {
    pub conversation_id: Option<String>,
    pub session_id: Option<String>,
}

/// The engine seam. The host owns claiming and settling; a `Runner` owns one thing - putting a claimed
/// task's prompt in front of a model - and says either which session it started or why it could not.
///
/// There is deliberately no production implementation in this crate: starting a turn belongs to the agent,
/// and the hub has no handle on it yet. Until one is installed the host claims nothing and says so on every
/// pass (`dispatch_once`), which is the honest state rather than a task that looks dispatched and never ran.
pub trait Runner: Send + Sync {
    fn start(&self, task: &OffPeakTask) -> Result<Started, String>;

    /// The run this runner started has ended, and the host is about to mark its task terminal. `outcome` is
    /// the engine's own event type (`turn.completed`, `turn.error`, `turn.interrupted`), passed through
    /// rather than pre-mapped so a runner that cares reads the engine's word, not ours.
    ///
    /// Default: nothing. A runner that only starts runs has nothing to release, and a default keeps every
    /// existing implementation compiling; this exists for a runner that holds a session or a socket open.
    fn finished(&self, _conversation_id: &str, _outcome: &str) {}
}

/// What one dispatch pass saw and did, returned so a test can assert the pass without reading the log.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct DispatchReport {
    /// Tasks that were dispatchable when the pass looked.
    pub due: usize,
    /// Tasks this pass took a claim on.
    pub claimed: usize,
    /// Tasks a runner accepted; their row is `running`.
    pub started: usize,
    /// Due tasks the pass could not even attempt because no runner was installed. The same fact as the
    /// `REEV_OFFPEAK_UNDISPATCHED` line, kept as a number so a test can assert it without reading stderr.
    pub undispatched: usize,
    /// `(task id, reason)` for each claim the runner refused.
    pub failed: Vec<(String, String)>,
}

pub struct OffPeakHost {
    service: Arc<OffPeakService>,
    hooks: Arc<Hooks>,
    /// `(kicked, condvar)`: the loop sleeps on this instead of polling, so `kick()` shortens the wait.
    gate: Arc<(Mutex<bool>, Condvar)>,
    /// The engine seam: `None` until something installs one, and while it is `None` nothing is claimed.
    runner: Mutex<Option<Arc<dyn Runner>>>,
    /// `(kicked, condvar)` for the dispatch loop. Separate from `gate` on purpose: each gate's flag is
    /// consumed by its own waiter, so one shared flag would lose a wake-up for whichever loop lost the race.
    dispatch_gate: Arc<(Mutex<bool>, Condvar)>,
    /// Set by the dispatch thread as its first statement. The boot proof's positive control: a loop that
    /// was never spawned leaves this false, so a test cannot pass on an unstarted thread.
    dispatch_started: Arc<AtomicBool>,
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
            // (`${origin}/api/v1/off-peak${path}`, packages/services/src/session/offPeakServerClient.ts:165); that origin is injected
            // (resolveOrigin :130, wired in packages/services/src/node.ts:2968-2976); the resolver returns
            // `new URL(buildRuntimeZCodeApiUrl(env, "/")).origin` (packages/services/src/session/offPeakRuntimeModel.ts:337), whose only
            // other branch is the localhost mock gateway under ZCODE_OFFPEAK_MOCK; and
            // buildRuntimeZCodeApiUrl -> resolveRuntimeZCodeEndpointOrigin defaults to
            // DEFAULT_ZCODE_ENDPOINT_ORIGIN = "https://zcode.z.ai" (packages/shared/src/zcodeEndpoint.ts:3, :205-233).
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
        let host = Arc::new(Self {
            service: Arc::new(OffPeakService::new(deps)),
            hooks,
            gate: Arc::new((Mutex::new(false), Condvar::new())),
            runner: Mutex::new(None),
            dispatch_gate: Arc::new((Mutex::new(false), Condvar::new())),
            dispatch_started: Arc::new(AtomicBool::new(false)),
        });
        // Startup recovery, before either loop starts. A row still `running` here belongs to a process that
        // died: the turn-end notification it was waiting for will never arrive, so it goes back to `queued`
        // and runs again on the next pass instead of sitting in `running` with its ticket unsettled. A claim
        // whose owner is gone is cleared the same way. The cost of the crash path is one repeated run, not a
        // stuck task.
        let _ = host.service.repo().recover_interrupted(now_ms());
        if arm_loop {
            // The one place the sync loop starts. It runs a cycle immediately: a process that restarted
            // with unsettled terminal rows or a live ticket recovers on its own, with no second path.
            let h = host.clone();
            let _ = std::thread::Builder::new().name("off-peak-sync".into()).spawn(move || h.run());
            // The second loop, same single place and the same flag: claim -> run -> settle. A host armed
            // in production has both; a test host built with `arm_loop = false` has neither, so no test
            // can pass by leaving a thread behind.
            let d = host.clone();
            let _ = std::thread::Builder::new().name("off-peak-run".into()).spawn(move || d.run_dispatch());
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

    /// Arm the scheduler tick: meant for when a ticket turns `ready`, i.e. when a task can be dispatched.
    ///
    /// Nothing in the tree calls this yet, and it is not a missing wire: with the dispatch loop running,
    /// an unarmed wake is a latency question, not a correctness one, because the next pass lists due tasks
    /// anyway and `DISPATCH_INTERVAL_MS` is what bounds the delay. It buys only that bound. Whoever wires
    /// it should know that before assuming an uncalled function means a broken one.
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
        let (dlock, dcv) = &*self.dispatch_gate;
        *dlock.lock().unwrap_or_else(|e| e.into_inner()) = true;
        dcv.notify_all();
    }

    /// Install the engine seam. Until this is called nothing is claimed (see `dispatch_once`).
    pub fn set_runner(&self, runner: Arc<dyn Runner>) {
        *self.runner.lock().unwrap_or_else(|e| e.into_inner()) = Some(runner);
        self.kick();
    }

    /// Whether a runner is installed. Production assembly installs one; a host built with `assemble`
    /// alone does not, which is the state `dispatch_once` reports as `undispatched`.
    pub fn has_runner(&self) -> bool {
        self.runner.lock().unwrap_or_else(|e| e.into_inner()).is_some()
    }

    /// Whether the dispatch thread has started. `false` on a host built with `arm_loop = false`.
    pub fn dispatch_loop_started(&self) -> bool {
        self.dispatch_started.load(Ordering::SeqCst)
    }

    /// One dispatch pass: take the due tasks, hand each to the runner, record what happened to it.
    ///
    /// A due task that is not started must be visible. With no runner the pass claims nothing, names every
    /// due task in `REEV_OFFPEAK_UNDISPATCHED` and leaves the row `queued`. With a runner that refuses, the
    /// claim is released with the reason (`attempt_count` +1, `last_error` set), the row stays `queued` for
    /// the next pass, and `REEV_OFFPEAK_DISPATCH_FAILED` names it. Neither path can leave a due task looking
    /// like it was dispatched.
    pub fn dispatch_once(&self, now: i64) -> DispatchReport {
        let mut report = DispatchReport::default();
        let runner = self.runner.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let due = match self.service.repo().list_due() {
            Ok(d) => d,
            Err(e) => {
                eprintln!("REEV_OFFPEAK_DISPATCH_SCAN_FAILED reason={e}");
                return report;
            }
        };
        report.due = due.len();
        let Some(runner) = runner else {
            report.undispatched = due.len();
            for t in &due {
                eprintln!("REEV_OFFPEAK_UNDISPATCHED task={} reason=no_runner queued_at={}", t.off_peak_task_id, t.queued_at);
            }
            return report;
        };
        let claimed = match self.service.repo().claim_due(now) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("REEV_OFFPEAK_DISPATCH_CLAIM_FAILED reason={e}");
                return report;
            }
        };
        report.claimed = claimed.len();
        for task in claimed {
            let id = task.off_peak_task_id.clone();
            let started = runner.start(&task);
            let (conversation_id, session_id) = match &started {
                Ok(s) => (s.conversation_id.clone(), s.session_id.clone()),
                Err(_) => (None, None),
            };
            let moved = match &started {
                Err(reason) => Err(reason.clone()),
                Ok(_) => match self.service.repo().mark_running(&id, now, conversation_id.as_deref(), session_id.as_deref(), task.server_ticket_id.as_deref()) {
                    Ok(Some(_)) => Ok(()),
                    // The row left `queued` while the claim was being taken (paused, cancelled): void the
                    // claim so nothing holds a dispatch that no longer has a task behind it.
                    Ok(None) => {
                        let _ = self.service.repo().release_claim(&id, None, now);
                        eprintln!("REEV_OFFPEAK_DISPATCH_VOID task={id} reason=no_longer_queued");
                        continue;
                    }
                    Err(e) => Err(format!("mark_running: {e}")),
                },
            };
            match moved {
                Ok(()) => {
                    report.started += 1;
                    eprintln!("REEV_OFFPEAK_DISPATCHED task={id} session={session_id:?} thread={}", std::thread::current().name().unwrap_or("unnamed"));
                }
                Err(reason) => {
                    let _ = self.service.repo().release_claim(&id, Some(&reason), now);
                    eprintln!("REEV_OFFPEAK_DISPATCH_FAILED task={id} reason={reason}");
                    report.failed.push((id, reason));
                }
            }
        }
        if report.started > 0 {
            self.hooks.changed();
        }
        report
    }

    /// The run's other end: a turn ended on a conversation a task is running under, so mark that task
    /// terminal with the outcome the engine reported. Without this the row stays `running` forever: the
    /// sync loop only settles terminal rows (`list_unsettled_terminal`), so the ticket is never acked and
    /// the slot stays held - the user's task never finishes and never reports.
    ///
    /// Keyed by conversation id because that is what a turn's end carries, and `mark_running` put it on the
    /// row. Returns the task id when a running task was bound to that conversation.
    pub fn run_finished(&self, conversation_id: &str, outcome: &str) -> Option<String> {
        let task = match self.service.repo().find_running_by_conversation(conversation_id) {
            Ok(t) => t?,
            Err(e) => {
                eprintln!("REEV_OFFPEAK_FINISH_LOOKUP_FAILED conversation={conversation_id} reason={e}");
                return None;
            }
        };
        if let Some(r) = self.runner.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            r.finished(conversation_id, outcome);
        }
        let status = match outcome {
            "turn.completed" => "completed",
            "turn.interrupted" => "cancelled",
            // `turn.error`, and anything the engine adds later that is not a clean end: the run did not
            // deliver, so the row says failed and carries the engine's own word as the reason.
            _ => "failed",
        };
        let reason = (status == "failed").then(|| outcome.to_string());
        match self.service.repo().mark_terminal(&task.off_peak_task_id, status, now_ms(), reason.as_deref(), None, None) {
            Ok(_) => {
                eprintln!("REEV_OFFPEAK_FINISHED task={} status={status} outcome={outcome}", task.off_peak_task_id);
                self.hooks.changed();
                // Wake the sync loop so the ticket settles on this pass instead of the next tick.
                self.kick();
                Some(task.off_peak_task_id)
            }
            Err(e) => {
                eprintln!("REEV_OFFPEAK_FINISH_FAILED task={} reason={e}", task.off_peak_task_id);
                None
            }
        }
    }

    fn run_dispatch(&self) {
        self.dispatch_started.store(true, Ordering::SeqCst);
        loop {
            let _ = self.dispatch_once(now_ms());
            self.wait_dispatch();
        }
    }

    fn wait_dispatch(&self) {
        let (lock, cv) = &*self.dispatch_gate;
        let mut kicked = lock.lock().unwrap_or_else(|e| e.into_inner());
        if *kicked {
            *kicked = false;
            return;
        }
        let (mut guard, _timeout) = cv
            .wait_timeout(kicked, Duration::from_millis(DISPATCH_INTERVAL_MS))
            .unwrap_or_else(|e| e.into_inner());
        *guard = false;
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
    use reev_services::off_peak::{ApiError, Availability, BatchStatus, CreateParams, SnapshotPatch, TakeTicket, TicketStatus};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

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
        settles: Mutex<Vec<String>>,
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
        fn settle(&self, ticket_id: &str) -> Result<(), ApiError> {
            self.settles.lock().unwrap().push(ticket_id.to_string());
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

    fn host_over(dir: &Path, api: Arc<FakeApi>, arm_loop: bool) -> (Arc<OffPeakHost>, Arc<OffPeakRepo>) {
        let repo = Arc::new(OffPeakRepo::open_in_memory().unwrap());
        let s = services(dir);
        s.set_model_catalog(catalog());
        (OffPeakHost::assemble(s, repo.clone(), api, arm_loop), repo)
    }

    /// A task that is due right now: created through the service (so its model resolves), then made
    /// dispatchable the way a `ready` ticket makes it, with a ticket id so settling has something to ack.
    fn seed_due(host: &Arc<OffPeakHost>, repo: &Arc<OffPeakRepo>) -> String {
        let id = match host.service().create_task(params()) {
            reev_services::off_peak::CreateResult::Ok { task, .. } => task.off_peak_task_id,
            other => panic!("create failed: {other:?}"),
        };
        repo.update_scheduling_snapshot(&id, SnapshotPatch { schedulable: Some(true), server_ticket_id: Some("tk-test".into()), ..Default::default() }).unwrap();
        id
    }

    struct RefusingRunner(String);
    impl Runner for RefusingRunner {
        fn start(&self, _task: &OffPeakTask) -> Result<Started, String> {
            Err(self.0.clone())
        }
    }

    struct AcceptingRunner;
    impl Runner for AcceptingRunner {
        fn start(&self, _task: &OffPeakTask) -> Result<Started, String> {
            Ok(Started { conversation_id: Some("conv-1".into()), session_id: Some("sess-1".into()) })
        }
    }

    /// P1. A task that is due and cannot be started leaves a trace: the row stays `queued`, the reason is
    /// on the row, and every pass that tried is counted. The converse control at the end is what makes this
    /// a test and not a description - a loop that never claims anything passes everything above it.
    #[test]
    fn a_due_task_that_cannot_be_started_is_never_silent() {
        let dir = tempfile::tempdir().unwrap();
        let api = Arc::new(FakeApi::default());
        let (host, repo) = host_over(dir.path(), api, false);
        let id = seed_due(&host, &repo);

        // No runner installed, which is the state a device is in until the engine seam is wired. The pass
        // reports the due task and claims nothing; the row is untouched.
        let r = host.dispatch_once(now_ms());
        assert_eq!((r.due, r.claimed, r.started), (1, 0, 0), "{r:?}");
        assert_eq!(r.undispatched, 1, "a due task with no runner is counted, not just logged");
        assert_eq!(repo.get(&id).unwrap().unwrap().status, "queued");
        assert_eq!(repo.dispatch_state(&id).unwrap().unwrap().0, 0, "nothing was attempted");

        // A runner that refuses: still queued, but now the attempt is on the record.
        host.set_runner(Arc::new(RefusingRunner("model unavailable".into())));
        let r = host.dispatch_once(now_ms());
        assert_eq!((r.claimed, r.started), (1, 0), "{r:?}");
        assert_eq!(r.failed.len(), 1);
        let row = repo.get(&id).unwrap().unwrap();
        assert_eq!(row.status, "queued", "a refused dispatch leaves the task for the next pass");
        let (attempts, last_error) = repo.dispatch_state(&id).unwrap().unwrap();
        assert_eq!(attempts, 1);
        assert_eq!(last_error.as_deref(), Some("model unavailable"));

        // Monotonic, not exact: these passes are serial, but the count is what a retry budget would read, so
        // the assertion is that it grows - never that it grows by one.
        host.dispatch_once(now_ms());
        assert!(repo.dispatch_state(&id).unwrap().unwrap().0 >= 2, "a second failed pass must count too");

        // Converse control: the same due task with a runner that accepts does get started.
        host.set_runner(Arc::new(AcceptingRunner));
        let r = host.dispatch_once(now_ms());
        assert_eq!(r.started, 1, "{r:?}");
        assert_eq!(repo.get(&id).unwrap().unwrap().status, "running");
    }

    /// P2. The whole arc in one pass each: due -> claimed -> running, then terminal -> settled exactly once,
    /// and a second pass does not dispatch a task that is already running.
    #[test]
    fn a_due_task_runs_once_and_settles_once() {
        let dir = tempfile::tempdir().unwrap();
        let api = Arc::new(FakeApi::default());
        let (host, repo) = host_over(dir.path(), api.clone(), false);
        let id = seed_due(&host, &repo);
        host.set_runner(Arc::new(AcceptingRunner));

        let r = host.dispatch_once(now_ms());
        assert_eq!((r.due, r.claimed, r.started), (1, 1, 1), "{r:?}");
        let row = repo.get(&id).unwrap().unwrap();
        assert_eq!(row.status, "running");
        assert_eq!(row.session_id.as_deref(), Some("sess-1"));
        assert_eq!(row.conversation_id.as_deref(), Some("conv-1"));

        // Nothing is due while it runs: the claim is not retaken and the runner is not asked again.
        let r = host.dispatch_once(now_ms());
        assert_eq!((r.due, r.claimed, r.started), (0, 0, 0), "a running task is not dispatchable: {r:?}");

        // The turn ends; the sync loop settles it, and the second cycle does not settle it twice.
        repo.mark_terminal(&id, "completed", now_ms(), None, None, None).unwrap();
        let _ = host.service().run_sync_cycle();
        let _ = host.service().run_sync_cycle();
        let settled = api.settles.lock().unwrap().clone();
        assert_eq!(settled, vec!["tk-test".to_string()], "settled exactly once");
        assert!(repo.get(&id).unwrap().unwrap().settled_at.is_some());
    }

    /// The dispatch half of the join, which cannot run in `--test host`: a task created through the
    /// registered tool is claimed, started and marked by the host's own pass. It needs the fake ticket
    /// API, because a real one takes a ticket (and a signed-in plan) before a row exists.
    #[test]
    fn a_task_created_through_the_registered_port_is_dispatched_by_the_host() {
        let dir = tempfile::tempdir().unwrap();
        let api = Arc::new(FakeApi::default());
        let (host, repo) = host_over(dir.path(), api, false);
        let port = host.port("/ws".into(), Arc::new(|| true), Arc::new(|| vec!["GLM-5.3".to_string()]));

        assert!(Arc::ptr_eq(&port.service, &host.service()), "the tools' port wraps the host's service");
        let (other, _) = host_over(dir.path(), Arc::new(FakeApi::default()), false);
        assert!(!Arc::ptr_eq(&port.service, &other.service()), "two hosts are two services");

        let mut reg = reev_agent_tools::Registry::new();
        let gate = reev_agent_tools::runtime::AgentTools::register_offpeak(&mut reg, port);
        assert_eq!(gate, [("OffPeakCreate", true), ("OffPeakList", true)], "a configured port advertises both tools");

        let ctx = reev_agent_tools::ToolCtx::new(
            "/ws",
            reev_agent_tools::perm::Permissions::new(reev_agent_tools::perm::Mode::Build, vec![]),
            Arc::new(reev_agent_tools::perm::DenyAsker),
        );
        ctx.call.lock().unwrap().session_id = "sess-order".into();
        ctx.allow_for_session("OffPeakCreate", None);
        let out = reg.execute(&ctx, "OffPeakCreate", json!({"title": "nightly", "prompt": "tidy the repo", "model": "GLM-5.3"}));
        assert!(!out.is_error, "{}", out.text);
        let id = out.meta["task"]["offPeakTaskId"].as_str().expect("a created task id").to_string();
        assert!(repo.get(&id).unwrap().is_some(), "the task is in the host's own table, not a copy of it");

        repo.update_scheduling_snapshot(&id, SnapshotPatch { schedulable: Some(true), ..Default::default() }).unwrap();
        host.set_runner(Arc::new(AcceptingRunner));
        let r = host.dispatch_once(now_ms());
        assert_eq!((r.due, r.started), (1, 1), "the host dispatches the task the tool created: {r:?}");
        assert_eq!(repo.get(&id).unwrap().unwrap().status, "running");
    }

    /// P3. The boot proof for the loop, in the shape of `maintenance_loop::production_boot_starts_the_loop`:
    /// a host assembled the way production assembles it claims a due task with nothing calling
    /// `dispatch_once` from the test. `dispatch_loop_started()` is the positive control - remove the spawn
    /// and it is false before the wait even begins.
    #[test]
    fn a_production_host_claims_with_no_external_tick() {
        let dir = tempfile::tempdir().unwrap();
        let api = Arc::new(FakeApi::default());
        let (host, repo) = host_over(dir.path(), api, true);
        let start_by = Instant::now() + Duration::from_secs(5);
        while !host.dispatch_loop_started() {
            assert!(Instant::now() < start_by, "assemble(arm_loop = true) never started the dispatch thread");
            std::thread::sleep(Duration::from_millis(10));
        }
        host.set_runner(Arc::new(AcceptingRunner));
        let id = seed_due(&host, &repo);
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let row = repo.get(&id).unwrap().unwrap();
            if row.status == "running" {
                break;
            }
            assert!(Instant::now() < deadline, "the boot loop never claimed a due task (status {})", row.status);
            std::thread::sleep(Duration::from_millis(25));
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

    /// The creator on the production seam. A due task started by the runner production installs
    /// (`offpeak_runner::install`) must enter the engine through the same two wire methods a typed message
    /// does - `session/create` then `session/send` - with no third method and no second entry point. The
    /// recorder is the only fake here: the runner, the dispatch pass and the task row are the production
    /// ones, which is what makes this the join and not a copy of it.
    use reev_agent_core::{AgentClient, AgentError};

    #[derive(Default)]
    struct RecordingAgent {
        calls: Mutex<Vec<(String, Value)>>,
        notify: Mutex<Option<reev_agent_core::NotifyFn>>,
    }

    impl RecordingAgent {
        /// Fire a notification the way the engine does, through the handler the backend installed at boot.
        fn fire(&self, method: &str, params: Value) {
            let h = self.notify.lock().unwrap().clone();
            (h.expect("a handler must be installed before a turn can end"))(method, params);
        }
    }

    impl AgentClient for RecordingAgent {
        fn request(&self, method: &str, params: Value) -> Result<Value, AgentError> {
            self.calls.lock().unwrap().push((method.to_string(), params.clone()));
            Ok(match method {
                "session/create" => json!({ "sessionId": "sess-1" }),
                _ => json!({ "accepted": true }),
            })
        }
        fn respond(&self, _id: &Value, _result: Value) {}
        fn respond_error(&self, _id: &Value, _code: i64, _message: &str) {}
        fn set_notification_handler(&self, f: reev_agent_core::NotifyFn) {
            *self.notify.lock().unwrap() = Some(f);
        }
        fn set_request_handler(&self, _f: reev_agent_core::HostRequestFn) {}
        fn close(&self) {}
    }

    #[test]
    fn a_due_task_starts_through_the_same_wire_calls_a_user_turn_takes() {
        let dir = tempfile::tempdir().unwrap();
        let api = Arc::new(FakeApi::default());
        let (host, repo) = host_over(dir.path(), api, false);
        let id = seed_due(&host, &repo);
        let agent = Arc::new(RecordingAgent::default());
        crate::offpeak_runner::install(&host, agent.clone());

        let r = host.dispatch_once(now_ms());
        assert_eq!((r.claimed, r.started), (1, 1), "{r:?}");
        let calls = agent.calls.lock().unwrap().clone();
        let methods: Vec<&str> = calls.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(methods, vec!["session/create", "session/send"], "the app's two methods, in the app's order: {calls:?}");
        let row = repo.get(&id).unwrap().unwrap();
        assert_eq!(row.status, "running");
        assert_eq!(row.session_id.as_deref(), Some("sess-1"), "the session the wire returned is on the row");
        assert_eq!(row.conversation_id.as_deref(), Some("sess-1"), "one idle-time run is one conversation");

        assert_eq!(calls[0].1["cwd"], json!("/ws"), "the create carries the task's workspace");
        assert_eq!(calls[0].1["mode"], json!("default"), "and the task's permission mode, as the picker sends it");
        assert_eq!(calls[1].1["sessionId"], json!("sess-1"));
        assert_eq!(calls[1].1["text"], json!("do it"), "the prompt goes in as a normal user turn");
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

    /// The run's other end, through the notification path only. Production dispatch claims the task, the
    /// production runner starts it, the engine's own turn-end notification arrives on the backend the hub
    /// builds, and the row ends terminal and settled. Nothing here calls `mark_terminal`.
    #[test]
    fn a_finished_turn_settles_its_task_through_the_notification_path() {
        use reev_protocol::services::SessionBackend;
        let dir = tempfile::tempdir().unwrap();
        let api = Arc::new(FakeApi::default());
        let (host, repo) = host_over(dir.path(), api.clone(), true);
        let agent = Arc::new(RecordingAgent::default());
        let backend = Arc::new(reev_protocol::services::AgentBackend::new(agent.clone()));
        {
            let h = host.clone();
            backend.on_turn_end(Arc::new(move |conversation_id: &str, outcome: &str| {
                h.run_finished(conversation_id, outcome);
            }));
        }
        backend.attach(Arc::new(|_ch: &str, _ev: &str, _d: Value| {}));
        // The wiring itself, at the only place it can be: the registry built with the agent, at boot. A
        // source assertion, not a red - the same shape `offpeak_boot` uses for `OffPeakHost::arm`.
        assert!(include_str!("lib.rs").contains("backend.on_turn_end("), "build_registry_with_agent_shared must wire the run's other end at boot");
        crate::offpeak_runner::install(&host, agent.clone());
        let id = seed_due(&host, &repo);

        let deadline = Instant::now() + Duration::from_secs(10);
        while repo.get(&id).unwrap().unwrap().status != "running" {
            assert!(Instant::now() < deadline, "the dispatch loop never claimed the due task");
            std::thread::sleep(Duration::from_millis(25));
        }
        assert_eq!(repo.get(&id).unwrap().unwrap().conversation_id.as_deref(), Some("sess-1"), "the run is bound to its conversation");

        // The turn ends, in the engine's own shape.
        agent.fire("session/event", json!({ "sessionId": "sess-1", "event": { "type": "turn.completed" } }));

        let deadline = Instant::now() + Duration::from_secs(10);
        while repo.get(&id).unwrap().unwrap().settled_at.is_none() {
            assert!(Instant::now() < deadline, "the finished turn never settled its task (status {})", repo.get(&id).unwrap().unwrap().status);
            std::thread::sleep(Duration::from_millis(25));
        }
        assert_eq!(repo.get(&id).unwrap().unwrap().status, "completed");
        assert_eq!(api.settles.lock().unwrap().clone(), vec!["tk-test".to_string()], "settled once, on the ticket the row carried");
    }

    /// The crash path, which no notification can cover: a row still `running` when a process starts is a
    /// process that died, so it goes back to `queued` at assembly and runs again on the next pass. The cost
    /// is one repeated run; the alternative is a task stuck in `running` with its ticket unsettled.
    #[test]
    fn a_run_left_running_by_a_dead_process_is_requeued_at_startup() {
        let dir = tempfile::tempdir().unwrap();
        let api = Arc::new(FakeApi::default());
        let repo = Arc::new(OffPeakRepo::open_in_memory().unwrap());
        let s = services(dir.path());
        s.set_model_catalog(catalog());
        let first = OffPeakHost::assemble(s.clone(), repo.clone(), api.clone(), false);
        let id = seed_due(&first, &repo);
        repo.mark_running(&id, now_ms(), Some("conv-dead"), Some("sess-dead"), Some("tk-test")).unwrap();
        assert_eq!(repo.get(&id).unwrap().unwrap().status, "running");

        // The next process: the host is assembled again over the same repo, which is what boot does.
        let _second = OffPeakHost::assemble(s, repo.clone(), api, false);
        let row = repo.get(&id).unwrap().unwrap();
        assert_eq!(row.status, "queued", "a running row at startup is a dead process, not a live run");
        assert_eq!(row.conversation_id.as_deref(), Some("conv-dead"), "the session is kept so the task can resume");
    }

}
