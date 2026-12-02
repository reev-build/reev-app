//! `client-config` channel: stub. The original `client-config/clientConfigService.ts`
//! is a pure server HTTP fetch (`GET /api/v1/client/configs` with a 1h cache) over
//! the app's ApiClient and endpoint settings; there is no local behavior to port.
//! Registered so the channel resolves; returns a minimal valid snapshot (`{code:0,data:{configs:{}}}`)
//! until the api client + endpoint settings wiring lands.
use super::{svc_err, Service, SvcResult};
use serde_json::Value;

pub struct ClientConfigService;

impl Default for ClientConfigService {
    fn default() -> Self {
        Self::new()
    }
}

impl ClientConfigService {
    pub fn new() -> Self {
        Self
    }
}

impl Service for ClientConfigService {
    fn channel(&self) -> &'static str {
        "client-config"
    }

    fn commands(&self) -> &'static [&'static str] {
        &["getSnapshot"]
    }

    fn call(&self, cmd: &str, _p: Value) -> SvcResult {
        match cmd {
            // On device there is no public config endpoint wiring yet: answer with the server's envelope and no configs,
            // which every consumer (coding-plan parser: `data.configs`) treats as "nothing configured".
            "getSnapshot" => Ok(serde_json::json!({"code": 0, "msg": "", "data": {"configs": {}}})),
            _ => Err(svc_err(
                "fault.clientConfig.failed",
                &format!("unknown command {cmd}"),
            )),
        }
    }
}
