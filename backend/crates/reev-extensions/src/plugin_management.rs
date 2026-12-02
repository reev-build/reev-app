//! `plugin-management` channel: thin forwarder to the agent (CLI) `plugins/*` protocol methods.
//! Mirrors pluginManagementService.ts: telemetry is stripped (host-only), the workspace target
//! is wrapped into `workspace: {workspacePath, workspaceIdentity, remoteSessionId, workspaceKey}`.
use reev_protocol::services::{svc_err, Service, SvcResult};
use serde_json::{json, Map, Value};
use std::sync::Arc;

/// Request/response access to the CLI agent's JSON-RPC (supplied by the supervisor bridge).
pub trait AgentClient: Send + Sync {
    fn request(&self, method: &str, params: Value) -> Result<Value, (String, String)>;
}

/// (host command, agent method, takes workspace target)
const MAP: &[(&str, &str, bool)] = &[
    ("listPlugins", "plugins/list", true),
    ("getPluginReferenceCatalog", "plugins/referenceCatalog", true),
    ("resolveSuggestedPluginReference", "plugins/resolveSuggestedReference", true),
    ("getPluginsOverview", "plugins/overview", true),
    ("addPluginMarketplace", "plugins/marketplace/add", true),
    ("removePluginMarketplace", "plugins/marketplace/remove", true),
    ("updatePluginMarketplace", "plugins/marketplace/update", true),
    ("installPlugin", "plugins/install", true),
    ("cancelPluginOperation", "plugins/cancelOperation", false),
    ("uninstallPlugin", "plugins/uninstall", true),
    ("updatePlugin", "plugins/update", true),
    ("restoreBuiltinPlugin", "plugins/restoreBuiltin", true),
    ("configurePlugin", "plugins/configure", true),
    ("resetPluginConfig", "plugins/resetConfig", true),
    ("validatePlugin", "plugins/validate", true),
    ("describePlugin", "plugins/describe", true),
    ("setPluginEnabled", "plugins/setEnabled", true),
];

const COMMANDS: &[&str] = &[
    "listPlugins", "getPluginReferenceCatalog", "resolveSuggestedPluginReference", "getPluginsOverview", "addPluginMarketplace",
    "removePluginMarketplace", "updatePluginMarketplace", "installPlugin", "cancelPluginOperation", "uninstallPlugin", "updatePlugin",
    "restoreBuiltinPlugin", "configurePlugin", "resetPluginConfig", "validatePlugin", "describePlugin", "setPluginEnabled",
];

pub struct PluginManagementSvc(pub Arc<dyn AgentClient>);

pub fn build_agent_params(params: &Value, with_workspace: bool) -> Result<Value, (String, String)> {
    let mut rest: Map<String, Value> = params.as_object().cloned().ok_or_else(|| svc_err("proto.invalidPayload", "params"))?;
    rest.remove("telemetry");
    if !with_workspace {
        return Ok(Value::Object(rest));
    }
    let path = rest.remove("workspacePath").and_then(|v| v.as_str().map(String::from)).filter(|s| !s.is_empty())
        .ok_or_else(|| svc_err("proto.invalidPayload", "workspacePath"))?;
    let ident = rest.remove("workspaceIdentity");
    let remote = rest.remove("remoteSessionId");
    let key = ident.as_ref().and_then(|v| v.as_str()).map(String::from).unwrap_or_else(|| path.clone());
    let mut ws = Map::new();
    ws.insert("workspacePath".into(), json!(path));
    if let Some(i) = ident { ws.insert("workspaceIdentity".into(), i); }
    if let Some(r) = remote { ws.insert("remoteSessionId".into(), r); }
    ws.insert("workspaceKey".into(), json!(key));
    rest.insert("workspace".into(), Value::Object(ws));
    Ok(Value::Object(rest))
}

impl Service for PluginManagementSvc {
    fn channel(&self) -> &'static str { "plugin-management" }
    fn commands(&self) -> &'static [&'static str] { COMMANDS }
    fn call(&self, command: &str, params: Value) -> SvcResult {
        let (_, method, ws) = MAP.iter().find(|(c, _, _)| *c == command).ok_or_else(|| svc_err("fault.service.unknownCommand", command))?;
        self.0.request(method, build_agent_params(&params, *ws)?)
    }
}

/// `AgentClient` over the Node CLI stdio bridge. Plugin operations can take minutes (marketplace I/O).
pub struct CliAgentClient {
    pub cli: Arc<reev_protocol::cli_bridge::CliClient>,
    pub timeout: std::time::Duration,
}

impl AgentClient for CliAgentClient {
    fn request(&self, method: &str, params: Value) -> Result<Value, (String, String)> {
        use reev_protocol::cli_bridge::CliError;
        self.cli.request(method, params, self.timeout).map_err(|e| match e {
            CliError::Remote { code, message, .. } => (format!("fault.agent.{code}"), message),
            CliError::Timeout(m) => ("fault.agent.timeout".to_string(), m),
            CliError::Closed(m) => ("fault.agent.closed".to_string(), m),
            CliError::Io(m) => ("fault.agent.io".to_string(), m),
        })
    }
}
