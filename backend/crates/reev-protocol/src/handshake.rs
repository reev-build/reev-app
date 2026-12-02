//! Explicit version handshake and per-connection scope.
//!
//! Steps: (1) the transport opens; (2) the client calls `hello` and the server answers with a
//! [`HelloMessage`] carrying the protocol version and capabilities; (3) the client calls
//! `initialize` with a [`ClientHello`]. The server rejects any other protocol version with
//! `fault.connection.versionMismatch` and the list of versions it speaks, so an old client can
//! show "update the app" instead of a parse error.
use crate::{PROTOCOL_VERSION, SUPPORTED_VERSIONS};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientMode {
    #[serde(rename = "desktop-continuous")]
    DesktopContinuous,
    #[serde(rename = "web-remote-replayable")]
    WebRemoteReplayable,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeliveryProfile {
    Continuous,
    Replayable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostCapabilities {
    pub native_dialogs: bool,
    pub local_terminal: bool,
    pub binary_frames: bool,
    pub compression: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace_hook_review: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub independent_plan_state: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workflow_run_deltas: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub history_first: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HelloMessage {
    pub kind: HelloKind,
    pub protocol_version: u32,
    pub connection_id: String,
    pub client_mode: ClientMode,
    pub delivery_profile: DeliveryProfile,
    pub server_time: serde_json::Number,
    pub capabilities: HostCapabilities,
    pub auth: AuthInfo,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HelloKind {
    #[serde(rename = "hello")]
    Hello,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuthInfo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ClientKind {
    Desktop,
    Web,
    MobileRemote,
    MobileApp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClientCaps {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace_hook_review_ui: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workflow_run_deltas: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub history_first: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClientHello {
    pub kind: ClientHelloKind,
    pub protocol_version: u32,
    pub client_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_kind: Option<ClientKind>,
    pub app_version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capabilities: Option<ClientCaps>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientHelloKind {
    #[serde(rename = "clientHello")]
    ClientHello,
}

impl HelloMessage {
    /// Server side: build the hello for a connection. Profile follows mode.
    pub fn new(
        connection_id: String,
        mode: ClientMode,
        server_time_ms: u64,
        capabilities: HostCapabilities,
    ) -> Self {
        Self {
            kind: HelloKind::Hello,
            protocol_version: PROTOCOL_VERSION,
            connection_id,
            client_mode: mode,
            delivery_profile: match mode {
                ClientMode::DesktopContinuous => DeliveryProfile::Continuous,
                _ => DeliveryProfile::Replayable,
            },
            server_time: server_time_ms.into(),
            capabilities,
            auth: AuthInfo::default(),
        }
    }
    /// Strict schema refinement: mode and profile must match; version must be ours.
    pub fn validate(&self) -> Result<(), HandshakeError> {
        if self.protocol_version != PROTOCOL_VERSION {
            return Err(HandshakeError::version_mismatch(self.protocol_version));
        }
        let want = match self.client_mode {
            ClientMode::DesktopContinuous => DeliveryProfile::Continuous,
            _ => DeliveryProfile::Replayable,
        };
        if self.delivery_profile != want {
            return Err(HandshakeError::new(
                "fault.connection.invalidHello",
                "clientMode and deliveryProfile must match",
            ));
        }
        if self.connection_id.is_empty() || self.connection_id.chars().count() > 256 {
            return Err(HandshakeError::new(
                "fault.connection.invalidConnectionId",
                "connectionId must be 1..=256 chars",
            ));
        }
        Ok(())
    }
    /// Mobile app profile: replayable, no native dialogs/terminal over the wire, JSON only.
    pub fn mobile_default_capabilities() -> HostCapabilities {
        HostCapabilities {
            native_dialogs: false,
            local_terminal: false,
            binary_frames: false,
            compression: "none".into(),
            workspace_hook_review: Some(true),
            independent_plan_state: Some(true),
            workflow_run_deltas: Some(true),
            history_first: Some(true),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{code}: {message}")]
pub struct HandshakeError {
    pub code: &'static str,
    pub message: String,
    pub supported_versions: Option<Vec<u32>>,
}
impl HandshakeError {
    fn new(code: &'static str, message: &str) -> Self {
        Self {
            code,
            message: message.into(),
            supported_versions: None,
        }
    }
    pub fn version_mismatch(got: u32) -> Self {
        Self {
            code: "fault.connection.versionMismatch",
            message: format!("protocol version {got} not supported"),
            supported_versions: Some(SUPPORTED_VERSIONS.to_vec()),
        }
    }
    /// JSON error body for an RPC error response.
    pub fn to_error_data(&self) -> Value {
        match &self.supported_versions {
            Some(v) => json!({"code": self.code, "supportedVersions": v}),
            None => json!({"code": self.code}),
        }
    }
}

/// Parse a clientHello from raw JSON. The version is read first so a different version yields
/// `versionMismatch` (with the supported list) instead of a generic schema error.
pub fn negotiate_client_hello(
    raw: &Value,
    host: &HostCapabilities,
) -> Result<ClientHello, HandshakeError> {
    if let Some(v) = raw.get("protocolVersion").and_then(Value::as_u64) {
        if v != PROTOCOL_VERSION as u64 {
            return Err(HandshakeError::version_mismatch(v as u32));
        }
    } else {
        return Err(HandshakeError::new(
            "fault.connection.invalidHello",
            "protocolVersion missing",
        ));
    }
    let hello: ClientHello = serde_json::from_value(raw.clone()).map_err(|e| HandshakeError {
        code: "fault.connection.invalidHello",
        message: e.to_string(),
        supported_versions: None,
    })?;
    if hello
        .capabilities
        .as_ref()
        .and_then(|c| c.workflow_run_deltas)
        == Some(true)
        && host.workflow_run_deltas != Some(true)
    {
        return Err(HandshakeError::new(
            "fault.connection.invalidHello",
            "client declared workflowRunDeltas but host did not advertise it",
        ));
    }
    Ok(hello)
}

/// Client side: check the server hello. Returns the capabilities to echo back.
pub fn check_server_hello(raw: &Value) -> Result<HelloMessage, HandshakeError> {
    match raw.get("protocolVersion").and_then(Value::as_u64) {
        Some(v) if v == PROTOCOL_VERSION as u64 => {}
        Some(v) => return Err(HandshakeError::version_mismatch(v as u32)),
        None => {
            return Err(HandshakeError::new(
                "fault.connection.invalidHello",
                "protocolVersion missing",
            ))
        }
    }
    let h: HelloMessage = serde_json::from_value(raw.clone()).map_err(|e| HandshakeError {
        code: "fault.connection.invalidHello",
        message: e.to_string(),
        supported_versions: None,
    })?;
    h.validate()?;
    Ok(h)
}

/// Keys the server injects itself and must never accept from a client.
pub const TRUSTED_ONLY_KEYS: &[&str] = &[
    "connectionId",
    "clientMode",
    "deliveryProfile",
    "subscriberScope",
    "workflowRunDeltas",
    "historyFirst",
];

pub fn strip_trusted_keys(params: &mut Value) {
    if let Some(m) = params.as_object_mut() {
        for k in TRUSTED_ONLY_KEYS {
            m.remove(*k);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    New,
    HelloSent,
    Ready,
    Closed,
}

/// Per-connection state on the server: handshake order, client binding, subscription ownership.
pub struct ConnectionScope {
    phase: Phase,
    pub connection_id: String,
    pub mode: ClientMode,
    bound_client: Option<String>,
    owned: std::collections::HashSet<(String, String)>,
    host_caps: HostCapabilities,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct Fault(pub &'static str);

impl ConnectionScope {
    pub fn new(connection_id: String, mode: ClientMode, host_caps: HostCapabilities) -> Self {
        Self {
            phase: Phase::New,
            connection_id,
            mode,
            bound_client: None,
            owned: Default::default(),
            host_caps,
        }
    }
    pub fn hello(&mut self, now_ms: u64) -> Result<HelloMessage, Fault> {
        if self.phase == Phase::Closed {
            return Err(Fault("fault.connection.closed"));
        }
        if self.phase == Phase::New {
            self.phase = Phase::HelloSent;
        }
        Ok(HelloMessage::new(
            self.connection_id.clone(),
            self.mode,
            now_ms,
            self.host_caps.clone(),
        ))
    }
    pub fn initialize(&mut self, raw: &Value) -> Result<ClientHello, HandshakeError> {
        match self.phase {
            Phase::Closed => {
                return Err(HandshakeError {
                    code: "fault.connection.closed",
                    message: "closed".into(),
                    supported_versions: None,
                })
            }
            Phase::New => {
                return Err(HandshakeError {
                    code: "fault.connection.helloRequired",
                    message: "call hello first".into(),
                    supported_versions: None,
                })
            }
            _ => {}
        }
        let h = negotiate_client_hello(raw, &self.host_caps)?;
        match &self.bound_client {
            Some(b) if *b != h.client_id => {
                return Err(HandshakeError {
                    code: "fault.connection.clientChanged",
                    message: "clientId cannot change".into(),
                    supported_versions: None,
                })
            }
            _ => self.bound_client = Some(h.client_id.clone()),
        }
        self.phase = Phase::Ready;
        Ok(h)
    }
    /// Gate for every other call.
    pub fn require_ready(&self) -> Result<(), Fault> {
        match self.phase {
            Phase::Ready => Ok(()),
            Phase::Closed => Err(Fault("fault.connection.closed")),
            _ => Err(Fault("fault.connection.handshakeRequired")),
        }
    }
    pub fn check_command_client(&self, client_id: &str) -> Result<(), Fault> {
        self.require_ready()?;
        if self.bound_client.as_deref() == Some(client_id) {
            Ok(())
        } else {
            Err(Fault("fault.command.clientMismatch"))
        }
    }
    pub fn own(&mut self, topic: &str, sub: &str) {
        self.owned.insert((topic.into(), sub.into()));
    }
    pub fn disown(&mut self, topic: &str, sub: &str) {
        self.owned.remove(&(topic.to_string(), sub.to_string()));
    }
    pub fn owns(&self, topic: &str, sub: &str) -> bool {
        self.owned.contains(&(topic.to_string(), sub.to_string()))
    }
    /// Same connection subscribing again to a topic replaces the old subscription.
    pub fn replace_subscription(&mut self, topic: &str, sub: &str) -> Option<String> {
        let old = self.owned.iter().find(|(t, _)| t == topic).cloned();
        if let Some(o) = &old {
            self.owned.remove(o);
        }
        self.owned.insert((topic.into(), sub.into()));
        old.map(|(_, s)| s)
    }
    /// Close: returns all owned subscriptions to unsubscribe.
    pub fn close(&mut self) -> Vec<(String, String)> {
        self.phase = Phase::Closed;
        self.owned.drain().collect()
    }
}
