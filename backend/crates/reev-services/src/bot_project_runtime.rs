//! Port of `packages/services/src/bot-project-runtime/` (index.ts + contract.ts):
//! a lease router over remote project connections for bot channels. It routes
//! existing Sources only: it never creates workspaces/sessions/agents and does
//! not own the accepted queue. The JS Proxy that asserted the lease on every
//! task-service call becomes `BotLeasedConnection::assert_valid` + a subscribe
//! path with generation-guarded re-admission; TS async becomes sync like the
//! rest of the hub services.

use std::sync::{Arc, Mutex};

use reev_data::identity::{parse_remote_workspace_identity, remote_host_id_from_workspace_identity};
use serde_json::Value;

// ── contract.ts types ──

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotRemoteTarget {
    pub workspace_path: String,
    pub workspace_identity: String,
    pub host_id: Option<String>,
}

/// Disposable handle (contract.ts BotRuntimeSubscription). Idempotent.
#[derive(Clone, Default)]
pub struct BotRuntimeSubscription {
    dispose: Arc<Mutex<Option<Box<dyn FnOnce() + Send>>>>,
}

impl std::fmt::Debug for BotRuntimeSubscription {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BotRuntimeSubscription")
    }
}

impl BotRuntimeSubscription {
    pub fn new(dispose: impl FnOnce() + Send + 'static) -> Self {
        Self { dispose: Arc::new(Mutex::new(Some(Box::new(dispose)))) }
    }
    pub fn noop() -> Self {
        Self::default()
    }
    pub fn dispose(&self) {
        if let Some(f) = crate::lock_recover(&self.dispose).take() {
            f();
        }
    }
}

pub struct RemoteHostEntry {
    pub id: String,
    pub membership_id: String,
}

pub struct RemoteLegacyWorkspace {
    pub workspace_identity: String,
    pub workspace_path: String,
}

pub struct RemoteDirectoryEntry {
    pub host_id: String,
    pub legacy_workspace: Option<RemoteLegacyWorkspace>,
}

pub struct RemoteProjectDirectory {
    pub hosts: Vec<RemoteHostEntry>,
    pub entries: Vec<RemoteDirectoryEntry>,
}

/// contract.ts Parameters<IZCodeTaskService["onDynamicTaskEvent"]>[0]
/// (only the fields the router itself inspects).
#[derive(Debug, Clone)]
pub struct DynamicTaskEventParams {
    pub workspace_path: String,
    pub workspace_identity: String,
    pub delivery_kind: String,
}

pub type BotEventCallback = Arc<dyn Fn(Value) + Send + Sync>;

/// One physical connection to a Source host. `owner` is the physical
/// generation token: the router compares identity, never owns or closes it.
pub trait BotProjectConnection: Send + Sync {
    /// Stable identity of the physical connection's owner (TS `owner: object`).
    fn owner(&self) -> usize;
    fn bind_workspace(&self, target: &BotRemoteTarget) -> Result<(), String>;
    fn sync_app_runtime_preferences(&self, preferences: &Value) -> Result<(), String>;
    fn subscribe_dynamic_task_events(
        &self,
        params: &DynamicTaskEventParams,
        receive: BotEventCallback,
    ) -> BotRuntimeSubscription;
    /// modelSelectionService.getView.
    fn model_selection_view(&self, params: Value) -> Result<Value, String>;
    /// IZCodeTaskService proxy: one remote call per task-service method, the
    /// params Value mirroring the TS call. A method the remote runtime does
    /// not implement (TS optional methods) returns an error starting with
    /// TASK_SERVICE_UNSUPPORTED_PREFIX; the default says the connection has
    /// no task-service bridge at all, which surfaces as a real error.
    fn task_service_call(&self, method: &str, params: Value) -> Result<Value, String> {
        let _ = (method, params);
        Err("Bot Source connection has no task service bridge".into())
    }
}

/// contract.ts BotProjectRuntimePort. The remote-project directory reads and
/// host connects go through the remote-projects lane; the host supplies them.
pub trait BotProjectRuntimePort: Send + Sync {
    fn read_directory(&self) -> Result<RemoteProjectDirectory, String>;
    fn connect_host(&self, host_id: &str) -> Result<(), String>;
    fn resolve_online(&self, host_id: &str) -> Option<Arc<dyn BotProjectConnection>>;
    fn on_connections_changed(&self, listener: Box<dyn Fn() + Send + Sync>) -> BotRuntimeSubscription;
    fn read_bound_targets(&self) -> Result<Vec<BotRemoteTarget>, String>;
    fn read_runtime_preferences(&self) -> Result<Value, String>;
    fn warn(&self, message: &str);
}

// ── index.ts router ──

struct Lease {
    host_id: String,
    membership_id: String,
    connection: Arc<dyn BotProjectConnection>,
}

pub struct BotProjectRuntime {
    port: Arc<dyn BotProjectRuntimePort>,
}

fn read_host(
    port: &Arc<dyn BotProjectRuntimePort>,
    target: &BotRemoteTarget,
) -> Result<Option<RemoteHostEntry>, String> {
    let parsed = parse_remote_workspace_identity(&target.workspace_identity)
        .filter(|p| p.workspace_path == target.workspace_path)
        .ok_or("Bot workspace identity/path mismatch")?;
    let directory = port.read_directory()?;
    let identity_host = remote_host_id_from_workspace_identity(&target.workspace_identity);
    if target.host_id.is_some() && parsed.source_server_id.is_some() {
        if target.host_id.as_deref() != identity_host.as_deref() {
            return Err("Bot host/identity mismatch".into());
        }
    }
    let legacy_host = directory.entries.iter().find_map(|e| {
        e.legacy_workspace.as_ref().and_then(|w| {
            (w.workspace_identity == target.workspace_identity
                && w.workspace_path == target.workspace_path)
                .then(|| e.host_id.clone())
        })
    });
    let wanted = target
        .host_id
        .clone()
        .or(legacy_host)
        .or(identity_host)
        .unwrap_or_default();
    Ok(directory.hosts.into_iter().find(|h| h.id == wanted))
}

impl BotProjectRuntime {
    pub fn new(port: Arc<dyn BotProjectRuntimePort>) -> Self {
        Self { port }
    }

    fn assert_lease(&self, target: &BotRemoteTarget, lease: &Lease) -> Result<(), String> {
        let host = read_host(&self.port, target)?;
        let changed = match &host {
            Some(h) => {
                h.id != lease.host_id
                    || h.membership_id != lease.membership_id
                    || self
                        .port
                        .resolve_online(&lease.host_id)
                        .map(|c| c.owner())
                        != Some(lease.connection.owner())
            }
            None => true,
        };
        if changed {
            return Err("Bot Source connection changed during admission".into());
        }
        Ok(())
    }

    fn admit(&self, target: &BotRemoteTarget) -> Result<Lease, String> {
        let host = read_host(&self.port, target)?;
        let connection = host
            .as_ref()
            .and_then(|h| self.port.resolve_online(&h.id));
        let (Some(host), Some(connection)) = (host, connection) else {
            return Err("Bot Source is offline or removed".into());
        };
        let lease = Lease {
            host_id: host.id,
            membership_id: host.membership_id,
            connection,
        };
        lease.connection.bind_workspace(target)?;
        self.assert_lease(target, &lease)?;
        Ok(lease)
    }

    pub fn is_connected(&self, target: &BotRemoteTarget) -> Result<bool, String> {
        let host = read_host(&self.port, target)?;
        Ok(host.is_some_and(|h| self.port.resolve_online(&h.id).is_some()))
    }

    /// TS ensureConnected returns { ok, message? } instead of throwing.
    pub fn ensure_connected(&self, target: &BotRemoteTarget) -> Result<(bool, Option<String>), String> {
        let Some(host) = read_host(&self.port, target)? else {
            return Ok((false, Some("Bot Source connection has been removed".into())));
        };
        let attempt = (|| -> Result<(), String> {
            self.port.connect_host(&host.id)?;
            let current = read_host(&self.port, target)?;
            if current.map(|c| c.membership_id) != Some(host.membership_id.clone())
                || self.port.resolve_online(&host.id).is_none()
            {
                return Err("Bot Source connection changed during reconnect".into());
            }
            Ok(())
        })();
        match attempt {
            Ok(()) => Ok((true, None)),
            Err(message) => Ok((false, Some(message))),
        }
    }

    /// TS getZCodeTaskService: admit, push runtime preferences, re-assert,
    /// then hand out a lease-checked handle.
    pub fn get_task_service(&self, target: &BotRemoteTarget) -> Result<BotLeasedConnection, String> {
        let lease = self.admit(target)?;
        let prefs = self.port.read_runtime_preferences()?;
        lease.connection.sync_app_runtime_preferences(&prefs)?;
        self.assert_lease(target, &lease)?;
        Ok(BotLeasedConnection {
            target: target.clone(),
            lease,
            port: self.port.clone(),
        })
    }

    /// TS getModelSelectionService: admit; getView calls assert the lease.
    pub fn get_model_selection_service(
        &self,
        target: &BotRemoteTarget,
    ) -> Result<BotLeasedConnection, String> {
        let lease = self.admit(target)?;
        Ok(BotLeasedConnection {
            target: target.clone(),
            lease,
            port: self.port.clone(),
        })
    }

    pub fn sync_app_runtime_preferences(&self, preferences: &Value) -> Result<(), String> {
        let mut hosts: Vec<String> = vec![];
        for target in self.port.read_bound_targets()? {
            let host = read_host(&self.port, &target)?;
            let Some(host) = host else { continue };
            if hosts.contains(&host.id) || self.port.resolve_online(&host.id).is_none() {
                continue;
            }
            hosts.push(host.id.clone());
            let lease = self.admit(&target)?;
            lease.connection.sync_app_runtime_preferences(preferences)?;
        }
        Ok(())
    }
}

/// The leased handle standing in for the JS Proxy over the task service:
/// consumers call `assert_valid()` before each operation (the Proxy's per-call
/// `assertLease`), and `subscribe_dynamic_task_events` for the wrapped
/// onDynamicTaskEvent with generation-guarded re-admission.
pub struct BotLeasedConnection {
    target: BotRemoteTarget,
    lease: Lease,
    port: Arc<dyn BotProjectRuntimePort>,
}

impl BotLeasedConnection {
    /// TS Proxy: every method call asserts the lease first.
    pub fn assert_valid(&self) -> Result<(), String> {
        let host = read_host(&self.port, &self.target)?;
        let changed = match &host {
            Some(h) => {
                h.id != self.lease.host_id
                    || h.membership_id != self.lease.membership_id
                    || self
                        .port
                        .resolve_online(&self.lease.host_id)
                        .map(|c| c.owner())
                        != Some(self.lease.connection.owner())
            }
            None => true,
        };
        if changed {
            return Err("Bot Source connection changed during admission".into());
        }
        Ok(())
    }

    pub fn connection(&self) -> &Arc<dyn BotProjectConnection> {
        &self.lease.connection
    }

    pub fn model_selection_view(&self, params: Value) -> Result<Value, String> {
        self.assert_valid()?;
        self.lease.connection.model_selection_view(params)
    }

    /// The wrapped onDynamicTaskEvent: only the current physical owner's
    /// future events are forwarded; nothing is cached or replayed.
    pub fn subscribe_dynamic_task_events(
        &self,
        params: &DynamicTaskEventParams,
        receive: BotEventCallback,
    ) -> Result<BotRuntimeSubscription, String> {
        if params.workspace_path != self.target.workspace_path
            || params.workspace_identity != self.target.workspace_identity
            || params.delivery_kind != "bot-channel-continuous"
        {
            return Err("Bot stream scope/delivery mismatch".into());
        }
        struct SubState {
            disposed: bool,
            generation: u64,
            owner: Option<usize>,
            subscription: Option<BotRuntimeSubscription>,
        }
        let state = Arc::new(Mutex::new(SubState {
            disposed: false,
            generation: 0,
            owner: None,
            subscription: None,
        }));

        let attach = {
            let state = state.clone();
            let receive = receive.clone();
            let port = self.port.clone();
            Arc::new(
                move |host_id: String,
                      connection: Arc<dyn BotProjectConnection>,
                      params: DynamicTaskEventParams| {
                    let owner = connection.owner();
                    let state = state.clone();
                    let receive = receive.clone();
                    let port = port.clone();
                    let sub = connection.subscribe_dynamic_task_events(
                        &params,
                        Arc::new(move |event| {
                            // Forward only this lease's physical owner's future events.
                            let online_owner =
                                port.resolve_online(&host_id).map(|c| c.owner());
                            let st = crate::lock_recover(&state);
                            if !st.disposed && st.owner == Some(owner) && online_owner == Some(owner)
                            {
                                drop(st);
                                receive(event);
                            }
                        }),
                    );
                    (owner, sub)
                },
            )
        };

        let (owner, sub) = attach(self.lease.host_id.clone(), self.lease.connection.clone(), params.clone());
        {
            let mut st = crate::lock_recover(&state);
            st.owner = Some(owner);
            st.subscription = Some(sub);
        }

        let initial_host_id = self.lease.host_id.clone();
        let target = self.target.clone();
        let port = self.port.clone();
        let params = params.clone();
        let changed_state = state.clone();
        let changed = self.port.on_connections_changed(Box::new(move || {
            {
                let st = crate::lock_recover(&changed_state);
                if st.disposed
                    || port.resolve_online(&initial_host_id).map(|c| c.owner()) == st.owner
                {
                    return;
                }
            }
            let current_generation = {
                let mut st = crate::lock_recover(&changed_state);
                st.generation += 1;
                if let Some(s) = st.subscription.take() {
                    s.dispose();
                }
                st.owner = None;
                st.generation
            };
            if port.resolve_online(&initial_host_id).is_none() {
                return;
            }
            // Sync re-admission (TS used a promise chain guarded by generation).
            let re_admit = (|| -> Result<Lease, String> {
                let host = read_host(&port, &target)?;
                let connection = host.as_ref().and_then(|h| port.resolve_online(&h.id));
                let (Some(host), Some(connection)) = (host, connection) else {
                    return Err("Bot Source is offline or removed".into());
                };
                let lease = Lease {
                    host_id: host.id,
                    membership_id: host.membership_id,
                    connection,
                };
                lease.connection.bind_workspace(&target)?;
                let check_host = read_host(&port, &target)?;
                let changed = match &check_host {
                    Some(h) => {
                        h.id != lease.host_id
                            || h.membership_id != lease.membership_id
                            || port.resolve_online(&lease.host_id).map(|c| c.owner())
                                != Some(lease.connection.owner())
                    }
                    None => true,
                };
                if changed {
                    return Err("Bot Source connection changed during admission".into());
                }
                Ok(lease)
            })();
            match re_admit {
                Ok(lease) => {
                    let (owner, sub) = attach(lease.host_id.clone(), lease.connection.clone(), params.clone());
                    let mut st = crate::lock_recover(&changed_state);
                    if !st.disposed && st.generation == current_generation {
                        st.owner = Some(owner);
                        st.subscription = Some(sub);
                    } else {
                        drop(st);
                        sub.dispose();
                    }
                }
                Err(e) => {
                    let st = crate::lock_recover(&changed_state);
                    if !st.disposed && st.generation == current_generation {
                        drop(st);
                        port.warn(&format!("Bot live subscription unavailable: {e}"));
                    }
                }
            }
        }));

        {
            let mut st = crate::lock_recover(&state);
            // Stash the changed-listener so dispose() can drop it.
            st.subscription = st.subscription.take().map(|s| {
                let changed = changed.clone();
                BotRuntimeSubscription::new(move || {
                    changed.dispose();
                    s.dispose();
                })
            });
        }
        let dispose_state = state.clone();
        let outer = BotRuntimeSubscription::new(move || {
            let (subscription,) = {
                let mut st = crate::lock_recover(&dispose_state);
                if st.disposed {
                    return;
                }
                st.disposed = true;
                st.generation += 1;
                (st.subscription.take(),)
            };
            if let Some(s) = subscription {
                s.dispose();
            }
        });
        Ok(outer)
    }
}

// ── resolveZCodeTaskServiceForContext (botsService.ts) ──

use crate::bots_service::callback::admin_required_error;
use crate::bots_service::commands::TaskServicePort;

/// Prefix of the error a BotProjectConnection returns for a task-service
/// method the remote runtime does not implement; routed optional TS methods
/// read it as "method absent" instead of a failure.
pub const TASK_SERVICE_UNSUPPORTED_PREFIX: &str = "taskService.unsupported:";

/// TS BotAdminRequiredError("remote", ...): the message is user-facing
/// verbatim (the RPC surface strips the prefix).
fn remote_unavailable(workspace_path: &str) -> String {
    admin_required_error(
        "remote",
        &format!("当前远端项目 {workspace_path} runtime 不可用，请发送 **/重连** 后重试。"),
    )
}

fn workspace_params(carrier: &Value) -> Value {
    let mut p = serde_json::Map::new();
    p.insert(
        "workspacePath".into(),
        carrier.get("workspacePath").cloned().unwrap_or(Value::Null),
    );
    p.insert(
        "workspaceIdentity".into(),
        carrier.get("workspaceIdentity").cloned().unwrap_or(Value::Null),
    );
    Value::Object(p)
}

/// TS resolveZCodeTaskServiceForContext: the local task service for local
/// contexts, a lease-asserted remote proxy for remote contexts, and the
/// admin-required "remote" error when the remote runtime cannot be leased
/// (TS's getZCodeTaskService null-return contract, including lease
/// admission failures).
pub struct RoutedTaskService {
    local: Arc<dyn TaskServicePort>,
    runtime: Option<Arc<BotProjectRuntime>>,
}

impl RoutedTaskService {
    pub fn new(local: Arc<dyn TaskServicePort>, runtime: Option<Arc<BotProjectRuntime>>) -> Self {
        Self { local, runtime }
    }

    /// Ok(None) = local route. `carrier` is the bot context, or a request
    /// Value that carries the workspace keys (renameTask).
    fn route(&self, carrier: &Value) -> Result<Option<BotLeasedConnection>, String> {
        let identity = carrier
            .get("workspaceIdentity")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty());
        let Some(identity) = identity else { return Ok(None) };
        let path = carrier
            .get("workspacePath")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let target = BotRemoteTarget {
            workspace_path: path.clone(),
            workspace_identity: identity.to_string(),
            host_id: carrier
                .get("hostId")
                .and_then(Value::as_str)
                .map(str::to_string),
        };
        let runtime = self
            .runtime
            .as_ref()
            .ok_or_else(|| remote_unavailable(&path))?;
        runtime
            .get_task_service(&target)
            .map(Some)
            .map_err(|_| remote_unavailable(&path))
    }

    /// One remote task-service call with the lease asserted first (the JS
    /// Proxy's per-call assertLease).
    fn call(conn: &BotLeasedConnection, method: &str, params: Value) -> Result<Value, String> {
        conn.assert_valid()?;
        conn.connection().task_service_call(method, params)
    }

    fn unsupported(err: &str) -> bool {
        err.starts_with(TASK_SERVICE_UNSUPPORTED_PREFIX)
    }
}

impl TaskServicePort for RoutedTaskService {
    fn list_tasks(&self, context: &Value) -> Result<Vec<Value>, String> {
        match self.route(context)? {
            None => self.local.list_tasks(context),
            Some(conn) => {
                let v = Self::call(&conn, "listTasks", workspace_params(context))?;
                Ok(v.as_array().cloned().unwrap_or_default())
            }
        }
    }

    fn task_snapshot(&self, context: &Value, task_id: &str) -> Result<Value, String> {
        match self.route(context)? {
            None => self.local.task_snapshot(context, task_id),
            Some(conn) => {
                let mut p = workspace_params(context);
                let m = p.as_object_mut().unwrap();
                m.insert("taskId".into(), Value::String(task_id.into()));
                m.insert("clientMode".into(), Value::String("desktop-continuous".into()));
                // TS key order: taskId first (call-site object literal).
                let mut ordered = serde_json::Map::new();
                ordered.insert("taskId".into(), m["taskId"].clone());
                ordered.insert("workspacePath".into(), m["workspacePath"].clone());
                ordered.insert("workspaceIdentity".into(), m["workspaceIdentity"].clone());
                ordered.insert("clientMode".into(), m["clientMode"].clone());
                Self::call(&conn, "getTaskSnapshot", Value::Object(ordered))
            }
        }
    }

    fn task_config_options(&self, context: &Value, task_id: &str) -> Result<Vec<Value>, String> {
        match self.route(context)? {
            None => self.local.task_config_options(context, task_id),
            Some(conn) => {
                let v = Self::call(
                    &conn,
                    "getTaskConfigOptions",
                    serde_json::json!({"taskId": task_id}),
                )?;
                Ok(v.as_array().cloned().unwrap_or_default())
            }
        }
    }

    fn cancel_bot_group_input(&self, context: &Value, request: &Value) -> Result<Value, String> {
        match self.route(context)? {
            None => self.local.cancel_bot_group_input(context, request),
            Some(conn) => Self::call(&conn, "cancelBotGroupInput", request.clone()),
        }
    }

    fn read_bot_topic_summaries(
        &self,
        task_id: &str,
        workspace_path: &str,
        workspace_identity: Option<&str>,
    ) -> Result<Option<Vec<Value>>, String> {
        let carrier = serde_json::json!({
            "workspacePath": workspace_path,
            "workspaceIdentity": workspace_identity,
        });
        match self.route(&carrier)? {
            None => self
                .local
                .read_bot_topic_summaries(task_id, workspace_path, workspace_identity),
            Some(conn) => {
                let mut p = serde_json::Map::new();
                p.insert("taskId".into(), Value::String(task_id.into()));
                p.insert("workspacePath".into(), Value::String(workspace_path.into()));
                if let Some(i) = workspace_identity {
                    p.insert("workspaceIdentity".into(), Value::String(i.into()));
                }
                match Self::call(&conn, "readBotTopicSummaries", Value::Object(p)) {
                    Ok(v) => Ok(Some(v.as_array().cloned().unwrap_or_default())),
                    Err(e) if Self::unsupported(&e) => Ok(None),
                    Err(e) => Err(e),
                }
            }
        }
    }

    fn submit_bot_group_input(&self, context: &Value, request: &Value) -> Option<Result<Value, String>> {
        match self.route(context) {
            Err(e) => Some(Err(e)),
            Ok(None) => self.local.submit_bot_group_input(context, request),
            Ok(Some(conn)) => match Self::call(&conn, "submitBotGroupInput", request.clone()) {
                Err(e) if Self::unsupported(&e) => None,
                other => Some(other),
            },
        }
    }

    fn rename_task(&self, request: &Value) -> Option<Result<(), String>> {
        match self.route(request) {
            Err(e) => Some(Err(e)),
            Ok(None) => self.local.rename_task(request),
            Ok(Some(conn)) => match Self::call(&conn, "renameTask", request.clone()) {
                Err(e) if Self::unsupported(&e) => None,
                other => Some(other.map(|_| ())),
            },
        }
    }

    fn set_mode(&self, context: &Value, request: &Value) -> Result<(), String> {
        match self.route(context)? {
            None => self.local.set_mode(context, request),
            Some(conn) => Self::call(&conn, "setMode", request.clone()).map(|_| ()),
        }
    }

    fn list_deleted_task_ids(&self, context: &Value) -> Result<Vec<String>, String> {
        match self.route(context)? {
            None => self.local.list_deleted_task_ids(context),
            Some(conn) => {
                let v = Self::call(&conn, "listDeletedTaskIds", workspace_params(context))?;
                Ok(v.as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default())
            }
        }
    }

    fn create_task(&self, context: &Value, request: &Value) -> Result<Value, String> {
        match self.route(context)? {
            None => self.local.create_task(context, request),
            Some(conn) => Self::call(&conn, "createTask", request.clone()),
        }
    }

    fn delete_task(&self, context: &Value, request: &Value) -> Result<(), String> {
        match self.route(context)? {
            None => self.local.delete_task(context, request),
            Some(conn) => Self::call(&conn, "deleteTask", request.clone()).map(|_| ()),
        }
    }

    fn resume_task(&self, context: &Value, request: &Value) -> Result<(), String> {
        match self.route(context)? {
            None => self.local.resume_task(context, request),
            Some(conn) => Self::call(&conn, "resumeTask", request.clone()).map(|_| ()),
        }
    }

    fn respond_elicitation(&self, context: &Value, request: &Value) -> Result<bool, String> {
        match self.route(context)? {
            None => self.local.respond_elicitation(context, request),
            Some(conn) => Self::call(&conn, "respondElicitation", request.clone())
                .map(|v| v.as_bool().unwrap_or(false)),
        }
    }

    fn send_prompt(&self, context: &Value, request: &Value) -> Result<(), String> {
        match self.route(context)? {
            None => self.local.send_prompt(context, request),
            Some(conn) => Self::call(&conn, "sendPrompt", request.clone()).map(|_| ()),
        }
    }

    fn get_task_model_selection(&self, context: &Value, request: &Value) -> Result<Option<Value>, String> {
        match self.route(context)? {
            None => self.local.get_task_model_selection(context, request),
            Some(conn) => Self::call(&conn, "getTaskModelSelection", request.clone())
                .map(|v| if v.is_null() { None } else { Some(v) }),
        }
    }

    fn bot_group_task_block_reason(
        &self,
        context: &Value,
        task_id: &str,
    ) -> Option<Result<Option<String>, String>> {
        match self.route(context) {
            Err(e) => Some(Err(e)),
            Ok(None) => self.local.bot_group_task_block_reason(context, task_id),
            Ok(Some(conn)) => {
                let mut p = workspace_params(context);
                p.as_object_mut()
                    .unwrap()
                    .insert("taskId".into(), Value::String(task_id.into()));
                match Self::call(&conn, "getBotGroupTaskBlockReason", p) {
                    Err(e) if Self::unsupported(&e) => None,
                    Err(e) => Some(Err(e)),
                    Ok(v) => Some(Ok(v.as_str().map(str::to_string))),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use serde_json::json;

    const HOST: &str = "remote:ssh:u@h:22:k";
    const IDENTITY: &str = "remote:ssh:u@h:22:k:/ws";

    fn target() -> BotRemoteTarget {
        BotRemoteTarget {
            workspace_path: "/ws".into(),
            workspace_identity: IDENTITY.into(),
            host_id: None,
        }
    }

    struct FakeConnection {
        owner: usize,
        bound: Mutex<Vec<BotRemoteTarget>>,
        synced: Mutex<Vec<Value>>,
        listeners: Mutex<Vec<BotEventCallback>>,
        sub_disposed: Arc<AtomicUsize>,
        task_calls: Mutex<Vec<(String, Value)>>,
        task_results: Mutex<Vec<Result<Value, String>>>,
    }

    impl FakeConnection {
        fn new(owner: usize) -> Arc<Self> {
            Arc::new(Self {
                owner,
                bound: Mutex::new(vec![]),
                synced: Mutex::new(vec![]),
                listeners: Mutex::new(vec![]),
                sub_disposed: Arc::new(AtomicUsize::new(0)),
                task_calls: Mutex::new(vec![]),
                task_results: Mutex::new(vec![]),
            })
        }
        fn push_event(&self, v: Value) {
            for l in self.listeners.lock().unwrap().iter() {
                l(v.clone());
            }
        }
    }

    impl BotProjectConnection for FakeConnection {
        fn owner(&self) -> usize {
            self.owner
        }
        fn bind_workspace(&self, target: &BotRemoteTarget) -> Result<(), String> {
            self.bound.lock().unwrap().push(target.clone());
            Ok(())
        }
        fn sync_app_runtime_preferences(&self, preferences: &Value) -> Result<(), String> {
            self.synced.lock().unwrap().push(preferences.clone());
            Ok(())
        }
        fn subscribe_dynamic_task_events(
            &self,
            _params: &DynamicTaskEventParams,
            receive: BotEventCallback,
        ) -> BotRuntimeSubscription {
            self.listeners.lock().unwrap().push(receive);
            let disposed = self.sub_disposed.clone();
            BotRuntimeSubscription::new(move || {
                disposed.fetch_add(1, Ordering::SeqCst);
            })
        }
        fn model_selection_view(&self, _params: Value) -> Result<Value, String> {
            Ok(json!({"view": 1}))
        }
        fn task_service_call(&self, method: &str, params: Value) -> Result<Value, String> {
            self.task_calls
                .lock()
                .unwrap()
                .push((method.to_string(), params));
            self.task_results
                .lock()
                .unwrap()
                .pop()
                .unwrap_or_else(|| Ok(json!([1])))
        }
    }

    struct FakePort {
        hosts: Mutex<Vec<RemoteHostEntry>>,
        online: Mutex<HashMap<String, Arc<FakeConnection>>>,
        changed_listeners: Mutex<Vec<Box<dyn Fn() + Send + Sync>>>,
        bound_targets: Mutex<Vec<BotRemoteTarget>>,
        connect_results: Mutex<Vec<Result<(), String>>>,
        warnings: Mutex<Vec<String>>,
    }

    impl FakePort {
        fn new() -> Self {
            Self {
                hosts: Mutex::new(vec![RemoteHostEntry {
                    id: HOST.into(),
                    membership_id: "m1".into(),
                }]),
                online: Mutex::new(HashMap::new()),
                changed_listeners: Mutex::new(vec![]),
                bound_targets: Mutex::new(vec![]),
                connect_results: Mutex::new(vec![]),
                warnings: Mutex::new(vec![]),
            }
        }
        fn go_online(&self, conn: Arc<FakeConnection>) {
            self.online.lock().unwrap().insert(HOST.into(), conn);
        }
        fn fire_changed(&self) {
            for l in self.changed_listeners.lock().unwrap().iter() {
                l();
            }
        }
    }

    impl std::fmt::Debug for BotLeasedConnection {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("BotLeasedConnection")
        }
    }

    impl BotProjectRuntimePort for FakePort {
        fn read_directory(&self) -> Result<RemoteProjectDirectory, String> {
            let hosts = self.hosts.lock().unwrap();
            Ok(RemoteProjectDirectory {
                hosts: hosts
                    .iter()
                    .map(|h| RemoteHostEntry {
                        id: h.id.clone(),
                        membership_id: h.membership_id.clone(),
                    })
                    .collect(),
                entries: vec![],
            })
        }
        fn connect_host(&self, _host_id: &str) -> Result<(), String> {
            self.connect_results.lock().unwrap().pop().unwrap_or(Ok(()))
        }
        fn resolve_online(&self, host_id: &str) -> Option<Arc<dyn BotProjectConnection>> {
            self.online
                .lock()
                .unwrap()
                .get(host_id)
                .map(|c| c.clone() as Arc<dyn BotProjectConnection>)
        }
        fn on_connections_changed(
            &self,
            listener: Box<dyn Fn() + Send + Sync>,
        ) -> BotRuntimeSubscription {
            self.changed_listeners.lock().unwrap().push(listener);
            BotRuntimeSubscription::noop()
        }
        fn read_bound_targets(&self) -> Result<Vec<BotRemoteTarget>, String> {
            Ok(self.bound_targets.lock().unwrap().clone())
        }
        fn read_runtime_preferences(&self) -> Result<Value, String> {
            Ok(json!({"pref": true}))
        }
        fn warn(&self, message: &str) {
            self.warnings.lock().unwrap().push(message.to_string());
        }
    }

    fn params() -> DynamicTaskEventParams {
        DynamicTaskEventParams {
            workspace_path: "/ws".into(),
            workspace_identity: IDENTITY.into(),
            delivery_kind: "bot-channel-continuous".into(),
        }
    }

    #[test]
    fn admit_binds_and_syncs_preferences() {
        let port = Arc::new(FakePort::new());
        let conn = FakeConnection::new(1);
        port.go_online(conn.clone());
        let rt = BotProjectRuntime::new(port.clone());
        let leased = rt.get_task_service(&target()).unwrap();
        assert_eq!(conn.bound.lock().unwrap().len(), 1);
        assert_eq!(conn.synced.lock().unwrap().len(), 1);
        assert!(leased.assert_valid().is_ok());
        assert!(rt.is_connected(&target()).unwrap());
    }

    #[test]
    fn mismatched_identity_is_rejected() {
        let port = Arc::new(FakePort::new());
        let rt = BotProjectRuntime::new(port.clone());
        let bad = BotRemoteTarget {
            workspace_path: "/other".into(),
            workspace_identity: IDENTITY.into(),
            host_id: None,
        };
        assert_eq!(
            rt.get_task_service(&bad).unwrap_err(),
            "Bot workspace identity/path mismatch"
        );
        let bad_host = BotRemoteTarget {
            host_id: Some("remote:ssh:u@h:22:other".into()),
            ..target()
        };
        assert_eq!(
            rt.get_task_service(&bad_host).unwrap_err(),
            "Bot Source is offline or removed"
        );
    }

    #[test]
    fn offline_source_and_reconnect_results() {
        let port = Arc::new(FakePort::new());
        let rt = BotProjectRuntime::new(port.clone());
        assert_eq!(
            rt.get_task_service(&target()).unwrap_err(),
            "Bot Source is offline or removed"
        );
        // ensureConnected: connect_host succeeds and the host comes online.
        let conn = FakeConnection::new(7);
        port.connect_results.lock().unwrap().push(Ok(()));
        // connect brings it online (host code would): emulate.
        port.go_online(conn.clone());
        let (ok, msg) = rt.ensure_connected(&target()).unwrap();
        assert!(ok, "{msg:?}");
        // connect_host failure surfaces as ok:false with the message.
        port.connect_results.lock().unwrap().push(Err("dial failed".into()));
        let (ok, msg) = rt.ensure_connected(&target()).unwrap();
        assert!(!ok);
        assert_eq!(msg.as_deref(), Some("dial failed"));
        // host removed from the directory: not a reconnectable error.
        port.hosts.lock().unwrap().clear();
        let (ok, msg) = rt.ensure_connected(&target()).unwrap();
        assert!(!ok);
        assert_eq!(msg.as_deref(), Some("Bot Source connection has been removed"));
    }

    #[test]
    fn owner_swap_invalidates_lease() {
        let port = Arc::new(FakePort::new());
        let conn = FakeConnection::new(1);
        port.go_online(conn);
        let rt = BotProjectRuntime::new(port.clone());
        let leased = rt.get_task_service(&target()).unwrap();
        // physical reconnect: new owner object under the same host id.
        port.go_online(FakeConnection::new(2));
        assert_eq!(
            leased.assert_valid().unwrap_err(),
            "Bot Source connection changed during admission"
        );
    }

    #[test]
    fn subscribe_forwards_only_current_owner_and_reattaches() {
        let port = Arc::new(FakePort::new());
        let conn1 = FakeConnection::new(1);
        port.go_online(conn1.clone());
        let rt = BotProjectRuntime::new(port.clone());
        let leased = rt.get_task_service(&target()).unwrap();
        let got = Arc::new(Mutex::new(vec![]));
        let got2 = got.clone();
        let sub = leased
            .subscribe_dynamic_task_events(
                &params(),
                Arc::new(move |v| got2.lock().unwrap().push(v)),
            )
            .unwrap();
        conn1.push_event(json!({"n": 1}));
        assert_eq!(got.lock().unwrap().len(), 1);
        // Owner swap: old events drop, connections-changed re-admits to the new owner.
        let conn2 = FakeConnection::new(2);
        port.go_online(conn2.clone());
        port.fire_changed();
        conn1.push_event(json!({"n": 2}));
        assert_eq!(got.lock().unwrap().len(), 1);
        assert_eq!(conn2.bound.lock().unwrap().len(), 1, "re-admit re-binds");
        conn2.push_event(json!({"n": 3}));
        assert_eq!(got.lock().unwrap().len(), 2);
        assert_eq!(got.lock().unwrap()[1]["n"], 3);
        sub.dispose();
        conn2.push_event(json!({"n": 4}));
        assert_eq!(got.lock().unwrap().len(), 2);
    }

    #[test]
    fn subscribe_rejects_scope_mismatch() {
        let port = Arc::new(FakePort::new());
        port.go_online(FakeConnection::new(1));
        let rt = BotProjectRuntime::new(port.clone());
        let leased = rt.get_task_service(&target()).unwrap();
        let mut p = params();
        p.delivery_kind = "mobile".into();
        assert_eq!(
            leased
                .subscribe_dynamic_task_events(&p, Arc::new(|_| {}))
                .unwrap_err(),
            "Bot stream scope/delivery mismatch"
        );
    }

    #[test]
    fn sync_preferences_dedupes_hosts_and_skips_offline() {
        let port = Arc::new(FakePort::new());
        let conn = FakeConnection::new(1);
        port.go_online(conn.clone());
        port.bound_targets.lock().unwrap().extend([target(), target()]);
        let rt = BotProjectRuntime::new(port.clone());
        rt.sync_app_runtime_preferences(&json!({"p": 1})).unwrap();
        assert_eq!(conn.synced.lock().unwrap().len(), 1);
    }

    // ── RoutedTaskService (resolveZCodeTaskServiceForContext) ──

    use crate::bots_service::commands::TaskServicePort;

    #[derive(Default)]
    struct RecordingLocal {
        calls: Mutex<Vec<String>>,
    }
    impl TaskServicePort for RecordingLocal {
        fn list_tasks(&self, _context: &Value) -> Result<Vec<Value>, String> {
            self.calls.lock().unwrap().push("listTasks".into());
            Ok(vec![json!({"taskId": "local"})])
        }
        fn task_snapshot(&self, _context: &Value, _task_id: &str) -> Result<Value, String> {
            self.calls.lock().unwrap().push("getTaskSnapshot".into());
            Ok(json!({"local": true}))
        }
        fn task_config_options(&self, _context: &Value, _task_id: &str) -> Result<Vec<Value>, String> {
            Ok(vec![])
        }
        fn cancel_bot_group_input(&self, _context: &Value, _request: &Value) -> Result<Value, String> {
            Ok(json!({"status": "accepted"}))
        }
        fn bot_group_task_block_reason(
            &self,
            _context: &Value,
            _task_id: &str,
        ) -> Option<Result<Option<String>, String>> {
            None
        }
    }

    fn remote_context() -> Value {
        json!({"workspacePath": "/ws", "workspaceIdentity": IDENTITY})
    }

    fn routed_runtime(conn: Arc<FakeConnection>) -> (Arc<FakePort>, Arc<BotProjectRuntime>) {
        let port = Arc::new(FakePort::new());
        port.go_online(conn);
        port.bound_targets.lock().unwrap().push(target());
        let rt = Arc::new(BotProjectRuntime::new(port.clone()));
        (port, rt)
    }

    #[test]
    fn local_context_routes_to_local_service() {
        let local = Arc::new(RecordingLocal::default());
        let svc = RoutedTaskService::new(local.clone(), None);
        let out = svc.list_tasks(&json!({"workspacePath": "/local"})).unwrap();
        assert_eq!(out, vec![json!({"taskId": "local"})]);
        assert_eq!(local.calls.lock().unwrap().as_slice(), ["listTasks"]);
    }

    #[test]
    fn remote_context_without_runtime_is_admin_required() {
        let svc = RoutedTaskService::new(Arc::new(RecordingLocal::default()), None);
        let err = svc.list_tasks(&remote_context()).unwrap_err();
        assert!(err.starts_with("BOT_ADMIN_REQUIRED:remote\u{1f}"), "{err}");
        assert!(err.contains("/ws"), "{err}");
    }

    #[test]
    fn remote_context_routes_through_leased_connection() {
        let conn = FakeConnection::new(1);
        let (_port, rt) = routed_runtime(conn.clone());
        let svc = RoutedTaskService::new(Arc::new(RecordingLocal::default()), Some(rt));
        conn.task_results
            .lock()
            .unwrap()
            .push(Ok(json!([{"taskId": "t1"}])));
        let out = svc.list_tasks(&remote_context()).unwrap();
        assert_eq!(out, vec![json!({"taskId": "t1"})]);
        let calls = conn.task_calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, "listTasks");
        assert_eq!(
            calls[0].1,
            json!({"workspacePath": "/ws", "workspaceIdentity": IDENTITY})
        );
    }

    #[test]
    fn snapshot_params_match_ts_call_shape() {
        let conn = FakeConnection::new(1);
        let (_port, rt) = routed_runtime(conn.clone());
        let svc = RoutedTaskService::new(Arc::new(RecordingLocal::default()), Some(rt));
        conn.task_results.lock().unwrap().push(Ok(json!({"ok": 1})));
        svc.task_snapshot(&remote_context(), "t9").unwrap();
        let calls = conn.task_calls.lock().unwrap();
        assert_eq!(calls[0].0, "getTaskSnapshot");
        assert_eq!(
            calls[0].1,
            json!({
                "taskId": "t9",
                "workspacePath": "/ws",
                "workspaceIdentity": IDENTITY,
                "clientMode": "desktop-continuous",
            })
        );
    }

    #[test]
    fn unsupported_optional_methods_read_as_absent() {
        let conn = FakeConnection::new(1);
        let (_port, rt) = routed_runtime(conn.clone());
        let svc = RoutedTaskService::new(Arc::new(RecordingLocal::default()), Some(rt));
        let uns = || {
            Err(format!(
                "{}readBotTopicSummaries",
                TASK_SERVICE_UNSUPPORTED_PREFIX
            ))
        };
        conn.task_results.lock().unwrap().extend([uns(), uns(), uns(), uns()]);
        assert_eq!(
            svc.read_bot_topic_summaries("t1", "/ws", Some(IDENTITY)).unwrap(),
            None
        );
        assert!(svc
            .submit_bot_group_input(&remote_context(), &json!({"taskId": "t1"}))
            .is_none());
        assert!(svc
            .rename_task(&json!({"taskId": "t1", "workspacePath": "/ws", "workspaceIdentity": IDENTITY}))
            .is_none());
        assert!(svc.bot_group_task_block_reason(&remote_context(), "t1").is_none());
    }

    #[test]
    fn lease_failure_is_admin_required_remote() {
        let port = Arc::new(FakePort::new());
        // Host offline: admission fails.
        port.bound_targets.lock().unwrap().push(target());
        let rt = Arc::new(BotProjectRuntime::new(port.clone()));
        let svc = RoutedTaskService::new(Arc::new(RecordingLocal::default()), Some(rt));
        let err = svc.list_tasks(&remote_context()).unwrap_err();
        assert!(err.starts_with("BOT_ADMIN_REQUIRED:remote\u{1f}"), "{err}");
    }
}
