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
        if let Some(f) = self.dispose.lock().unwrap().take() {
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
                            let st = state.lock().unwrap();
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
            let mut st = state.lock().unwrap();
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
                let st = changed_state.lock().unwrap();
                if st.disposed
                    || port.resolve_online(&initial_host_id).map(|c| c.owner()) == st.owner
                {
                    return;
                }
            }
            let current_generation = {
                let mut st = changed_state.lock().unwrap();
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
                    let mut st = changed_state.lock().unwrap();
                    if !st.disposed && st.generation == current_generation {
                        st.owner = Some(owner);
                        st.subscription = Some(sub);
                    } else {
                        drop(st);
                        sub.dispose();
                    }
                }
                Err(e) => {
                    let st = changed_state.lock().unwrap();
                    if !st.disposed && st.generation == current_generation {
                        drop(st);
                        port.warn(&format!("Bot live subscription unavailable: {e}"));
                    }
                }
            }
        }));

        {
            let mut st = state.lock().unwrap();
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
                let mut st = dispose_state.lock().unwrap();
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
    }

    impl FakeConnection {
        fn new(owner: usize) -> Arc<Self> {
            Arc::new(Self {
                owner,
                bound: Mutex::new(vec![]),
                synced: Mutex::new(vec![]),
                listeners: Mutex::new(vec![]),
                sub_disposed: Arc::new(AtomicUsize::new(0)),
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
}
