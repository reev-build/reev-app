//! Host wiring for MCP sampling: the gate's model and approver backed by the engine.
//! The model call runs host-side on the session's active model (the MCP server never sees credentials or history);
//! approval goes to the user through the normal permission channel.
use crate::mcp_sampling::{Approver, SamplingModel, SamplingRequest, SamplingResponse};
use reev_agent_core::{Engine, HostSample};
use std::sync::Arc;

/// Which session the request belongs to (its model, usage and permission prompt). None = no session context.
pub type SessionOf = Arc<dyn Fn() -> Option<String> + Send + Sync>;

pub struct EngineSampler {
    pub engine: Engine,
    pub session: SessionOf,
}
impl SamplingModel for EngineSampler {
    fn sample(&self, r: &SamplingRequest) -> Result<SamplingResponse, String> {
        let sid = (self.session)();
        let (model, stop_reason, text) = self.engine.host_sample(sid.as_deref(), &HostSample { server: r.server.clone(), system: r.system_prompt.clone(), messages: r.messages.clone(), max_tokens: r.max_tokens, temperature: r.temperature })?;
        Ok(SamplingResponse { text, model, stop_reason })
    }
}

pub struct EngineApprover {
    pub engine: Engine,
    pub session: SessionOf,
}
impl Approver for EngineApprover {
    fn approve(&self, server: &str, summary: &str) -> bool {
        let sid = (self.session)();
        self.engine.host_approval(sid.as_deref(), "mcp_sampling", &format!("MCP server `{server}` asks to run a model request"), summary)
    }
}
