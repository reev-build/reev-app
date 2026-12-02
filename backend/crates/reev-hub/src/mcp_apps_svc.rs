//! `mcp-apps` channel: hub-side MCP app resource reads for the shell's plugin pane.
//! `readResource {serverName, uri}` returns the MCP `resources/read` result
//! ({contents: [{uri, mimeType, text|blob, _meta?}], _meta?}), enforcing the 8 MiB
//! ui-resource read cap. OAuth tokens stay server-side: the hub's MCP client attaches
//! them from the vault (TokenStore), they never cross RPC.
use reev_protocol::services::{svc_err, Service, SvcResult};
use serde_json::Value;

pub struct McpAppsSvc(pub std::path::PathBuf, pub crate::vault_glue::HubVault, pub std::sync::OnceLock<reev_agent_tools::mcp_client::McpManager>);
impl Service for McpAppsSvc {
    fn channel(&self) -> &'static str { "mcp-apps" }
    fn commands(&self) -> &'static [&'static str] { &["readResource", "beginAuth", "authStatus", "uiMessage", "completeAuth"] }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        match c {
            // o56: guest iframe -> server bridge; forwards to the named connected server via the shared manager.
            "uiMessage" => {
                let name = p.get("serverName").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).ok_or_else(|| svc_err("proto.invalidPayload", "serverName"))?;
                let msg = p.get("message").cloned().unwrap_or(Value::Null);
                let mgr = self.2.get_or_init(|| crate::vault_glue::build_mcp_manager(&self.0, None, &self.1));
                mgr.ui_message(name, &msg).map_err(|e| svc_err("fault.service.mcp", &e))
            }
            "readResource" => {
                let name = p.get("serverName").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).ok_or_else(|| svc_err("proto.invalidPayload", "serverName"))?;
                let uri = p.get("uri").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).ok_or_else(|| svc_err("proto.invalidPayload", "uri"))?;
                let ws = p.get("workspacePath").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(std::path::PathBuf::from);
                let mut rec = reev_extensions::mcp::effective_user_servers(&self.0);
                rec.extend(reev_extensions::mcp::read_servers(reev_extensions::mcp::Source::Zcode, &self.0, ws.as_deref()));
                rec.extend(reev_extensions::mcp::read_servers(reev_extensions::mcp::Source::Agents, &self.0, ws.as_deref()));
                let rec = rec
                    .into_iter()
                    .find(|r| r.name == name && r.enabled)
                    .ok_or_else(|| svc_err("fault.service.notFound", "mcp server"))?;
                let client = reev_agent_tools::mcp_remote::connect_remote_with(name, &rec.config, &self.1)
                    .map_err(|e| svc_err("fault.service.mcp", &e))?;
                let res = client.read_resource(uri).map_err(|e| svc_err("fault.service.mcp", &e))?;
                if let Some(contents) = res.get("contents").and_then(|c| c.as_array()) {
                    for c in contents {
                        let n = c.get("text").and_then(|t| t.as_str()).map(|t| t.len())
                            .or_else(|| c.get("blob").and_then(|b| b.as_str()).map(|b| b.len() * 3 / 4))
                            .unwrap_or(0);
                        if n > reev_protocol::mcp_apps::MCP_APPS_UI_READ_RESOURCE_MAX_BYTES {
                            return Err(svc_err("fault.service.tooLarge", "resource exceeds the 8 MiB ui read cap"));
                        }
                    }
                }
                Ok(res)
            }
            // OAuth authorization-code begin: {serverName, redirectUri, workspacePath?} ->
            // status.authorization {type:"oauth_authorization_code", authorizationUrl, startedAt}.
            // The shell opens authorizationUrl; the hub's loopback callback route completes the
            // flow (state-correlated) and persists tokens to the vault.
            "beginAuth" => {
                let name = p.get("serverName").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).ok_or_else(|| svc_err("proto.invalidPayload", "serverName"))?;
                let redirect = p.get("redirectUri").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).ok_or_else(|| svc_err("proto.invalidPayload", "redirectUri"))?;
                let ws = p.get("workspacePath").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(std::path::PathBuf::from);
                let mut rec = reev_extensions::mcp::effective_user_servers(&self.0);
                rec.extend(reev_extensions::mcp::read_servers(reev_extensions::mcp::Source::Zcode, &self.0, ws.as_deref()));
                rec.extend(reev_extensions::mcp::read_servers(reev_extensions::mcp::Source::Agents, &self.0, ws.as_deref()));
                let rec = rec.into_iter().find(|r| r.name == name).ok_or_else(|| svc_err("fault.service.notFound", "mcp server"))?;
                let store: std::sync::Arc<dyn reev_agent_tools::mcp_oauth_flow::TokenStore> = std::sync::Arc::new(self.1.clone());
                reev_agent_tools::mcp_oauth_flow::global()
                    .begin_with(name, &rec.config, redirect, Some(store), &reev_agent_tools::mcp_oauth_flow::http_get)
                    .map_err(|e| svc_err("fault.service.oauth", &e))
            }
            // {serverName} -> {authorized, pending}: authorized means a refresh token is stored.
            "authStatus" => {
                let name = p.get("serverName").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).ok_or_else(|| svc_err("proto.invalidPayload", "serverName"))?;
                let store: std::sync::Arc<dyn reev_agent_tools::mcp_oauth_flow::TokenStore> = std::sync::Arc::new(self.1.clone());
                let authorized = store.get(&reev_agent_tools::mcp_oauth_flow::refresh_key(name)).ok().flatten().is_some();
                let pending = reev_agent_tools::mcp_oauth_flow::global().has_pending(name);
                Ok(serde_json::json!({"authorized": authorized, "pending": pending}))
            }
                        // OAuth flow step 2 for shells whose WebView cannot reach the hub's loopback
            // listener: {serverName, state, code?, error?, channel_id?, utm_source?, utm_campaign?}.
            // Equivalent to the GET /oauth/mcp/callback route; correlates by `state`.
            "completeAuth" => {
                let name = p.get("serverName").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).ok_or_else(|| svc_err("proto.invalidPayload", "serverName"))?;
                let mut params = std::collections::HashMap::new();
                for k in ["state", "code", "authCode", "error", "channel_id", "utm_source", "utm_campaign"] {
                    if let Some(v) = p.get(k).and_then(|v| v.as_str()) { params.insert(k.to_string(), v.to_string()); }
                }
                if !params.contains_key("state") { return Err(svc_err("proto.invalidPayload", "state")); }
                if !reev_agent_tools::mcp_oauth_flow::global().has_pending(name) {
                    return Err(svc_err("fault.service.oauth", "no pending flow for server"));
                }
                reev_agent_tools::mcp_oauth_flow::global()
                    .complete(&params)
                    .map_err(|e| svc_err("fault.service.oauth", &e))
            }
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn svc() -> McpAppsSvc {
        let d = tempfile::tempdir().unwrap();
        let cs = std::sync::Arc::new(reev_services::credential::CredentialService::new(
            d.path().join("c.json"),
            reev_services::cipher::Cipher::from_secret("k"),
        ));
        McpAppsSvc(std::path::PathBuf::from("/nonexistent"), crate::vault_glue::install(cs), std::sync::OnceLock::new())
    }

    #[test]
    fn commands_listed() {
        assert_eq!(svc().commands(), ["readResource", "beginAuth", "authStatus", "uiMessage", "completeAuth"]);
    }

    #[test]
    fn complete_auth_requires_server_and_state() {
        let s = svc();
        let e = s.call("completeAuth", json!({})).unwrap_err();
        assert_eq!(e.0, "proto.invalidPayload");
        let e = s.call("completeAuth", json!({"serverName":"x"})).unwrap_err();
        assert_eq!(e.0, "proto.invalidPayload");
    }

    #[test]
    fn complete_auth_without_pending_flow_errors() {
        let s = svc();
        let e = s.call("completeAuth", json!({"serverName":"nope","state":"s1","code":"c1"})).unwrap_err();
        assert_eq!(e.0, "fault.service.oauth");
        assert!(e.1.contains("no pending flow"));
    }
}
