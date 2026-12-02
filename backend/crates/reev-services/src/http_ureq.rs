//! `HttpClient` over ureq with rustls (pure Rust TLS + webpki roots, no OpenSSL: builds for Android).
use crate::oauth_providers::{HttpClient, HttpRequest, HttpResponse};
use std::time::Duration;

pub struct UreqClient {
    agent: ureq::Agent,
}

impl Default for UreqClient {
    fn default() -> Self { Self::new() }
}

impl UreqClient {
    pub fn new() -> Self {
        Self { agent: ureq::AgentBuilder::new().user_agent("zcode-hub").build() }
    }
    /// SSRF-guarded variant: DNS answers are verified against the net_guard block list at resolve
    /// time (no check/connect race). Use for fetches whose URL is user- or config-supplied; keep
    /// the default client for fixed first-party endpoints and intentional local providers.
    pub fn guarded() -> Self {
        Self { agent: ureq::AgentBuilder::new().resolver(crate::net_guard::GuardedResolver::new()).user_agent("zcode-hub").build() }
    }

    /// Guarded with an opt-in allow-local list (intentional local providers, e.g. a home
    /// Ollama). Hub wiring builds this from the user's provider config.
    pub fn guarded_with(config: crate::net_guard::NetGuardConfig) -> Self {
        Self { agent: ureq::AgentBuilder::new().resolver(crate::net_guard::GuardedResolver::with_config(config)).user_agent("zcode-hub").build() }
    }
}

impl HttpClient for UreqClient {
    fn send(&self, r: HttpRequest) -> Result<HttpResponse, String> {
        let mut req = self.agent.request(r.method, &r.url).timeout(Duration::from_millis(r.timeout_ms.max(1)));
        for (k, v) in &r.headers { req = req.set(k, v); }
        let res = match r.body {
            Some(b) => req.send_string(&b),
            None => req.call(),
        };
        match res {
            Ok(resp) => Self::done(resp),
            // 4xx/5xx still carry a body the callers interpret
            Err(ureq::Error::Status(_, resp)) => Self::done(resp),
            Err(ureq::Error::Transport(t)) => Err(t.to_string()),
        }
    }
}
impl UreqClient {
    fn done(resp: ureq::Response) -> Result<HttpResponse, String> {
        let status = resp.status();
        let body = resp.into_string().map_err(|e| e.to_string())?;
        Ok(HttpResponse { status, body })
    }
}
