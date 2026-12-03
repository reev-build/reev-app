//! Live MCP pin gate: the device build retains its McpManager and exposes the withheld set and
//! the approval release to the host/mcp-pins channel (`pending` / `approveLive`). Approvals hash
//! the manager's own tool infos, never anything the caller supplies: the whole point of pinning
//! is that the client cannot self-attest.
use reev_agent_tools::mcp_client::McpManager;
use reev_agent_tools::runtime::AgentTools;
use reev_extensions::pinning::{LivePins, Pins, Status};
use serde_json::{json, Value};
use std::sync::Arc;

pub struct LiveMcpPins {
    mgr: Arc<McpManager>,
    pins: Pins,
    tools: Arc<AgentTools>,
}

impl LiveMcpPins {
    pub fn new(mgr: Arc<McpManager>, pins: Pins, tools: Arc<AgentTools>) -> Self {
        Self { mgr, pins, tools }
    }
}

impl LivePins for LiveMcpPins {
    fn pending(&self) -> Vec<Value> {
        let mut out = vec![];
        for (server, infos) in self.mgr.tool_infos() {
            for (info, (name, st)) in infos.iter().zip(self.pins.check(&server, &infos)) {
                let status = match st {
                    Status::New => "new",
                    Status::Changed => "changed",
                    Status::Approved => continue,
                };
                out.push(json!({"server": server, "tool": name, "status": status, "description": info["description"]}));
            }
        }
        out
    }

    fn approve_live(&self, server: &str, names: Option<&[String]>) -> Result<Value, String> {
        let infos = self
            .mgr
            .tool_infos()
            .into_iter()
            .find(|(s, _)| s == server)
            .map(|(_, i)| i)
            .ok_or_else(|| format!("unknown MCP server: {server}"))?;
        // A caller can only name tools the server actually offers; anything else is refused
        // rather than silently ignored.
        if let Some(ns) = names {
            for n in ns {
                if !infos.iter().any(|i| i["name"].as_str() == Some(n.as_str())) {
                    return Err(format!("server {server} has no tool named {n}"));
                }
            }
        }
        let was_withheld: Vec<String> = self
            .pins
            .check(server, &infos)
            .into_iter()
            .filter(|(_, s)| *s != Status::Approved)
            .map(|(n, _)| n)
            .collect();
        let approved = self.pins.approve(server, &infos, names).map_err(|e| e.to_string())?;
        // Release only tools that were withheld and are now approved; already-live tools are untouched.
        let now = self.pins.check(server, &infos);
        let released: Vec<String> = now
            .into_iter()
            .filter(|(n, s)| *s == Status::Approved && was_withheld.contains(n))
            .map(|(n, _)| n)
            .collect();
        // tools_for preserves the tool_infos order (the order tools_pinned already relies on),
        // so the zip pairs each live tool with its own info entry.
        let mut registered = vec![];
        for (t, info) in self.mgr.tools_for(server).into_iter().zip(infos.iter()) {
            let short = info["name"].as_str().unwrap_or_default();
            if released.iter().any(|r| r == short) {
                let full = t.name().to_string();
                self.tools.register_tool(t);
                registered.push(full);
            }
        }
        Ok(json!({"approved": approved, "registered": registered}))
    }
}
