//! `client-config` channel: stub. The original `client-config/clientConfigService.ts`
//! is a pure server HTTP fetch (`GET /api/v1/client/configs` with a 1h cache) over
//! the app's ApiClient and endpoint settings; there is no local behavior to port.
//! Registered so the channel resolves; returns `fault.clientConfig.unavailable`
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
            "getSnapshot" => Err(svc_err(
                "fault.clientConfig.unavailable",
                "client-config/getSnapshot requires the public config endpoint and api client; stub until that wiring lands",
            )),
            _ => Err(svc_err(
                "fault.clientConfig.failed",
                &format!("unknown command {cmd}"),
            )),
        }
    }
}
