//! Blocking HTTP streaming transport. The trait keeps the clients testable and lets the host inject its own stack.
use std::time::Duration;

pub struct HttpRequest<'a> {
    pub url: &'a str,
    pub headers: &'a [(String, String)],
    pub body: &'a [u8],
}
#[derive(Debug, Clone, PartialEq)]
pub enum TransportError {
    /// Non-2xx. `body` is the (capped) error payload.
    Status { status: u16, retry_after: Option<Duration>, body: String },
    Io(String),
}
pub trait HttpTransport: Send + Sync {
    /// POST and stream the response body in chunks to `on_chunk`; it returns false to abort (cancel).
    fn post_stream(&self, req: &HttpRequest, on_chunk: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), TransportError>;
    /// The read timeout this transport will actually apply to `url` (max silence between body chunks),
    /// after any per-host adaptive adjustment. `None` = this transport cannot state one; never a
    /// configured default standing in for an unknown.
    fn read_timeout_ms(&self, url: &str) -> Option<u64>;
}

#[cfg(feature = "net")]
pub use net::UreqTransport;

#[cfg(feature = "net")]
mod net {
    use super::*;
    use std::io::Read;

    /// ureq 2 + rustls (ring) + webpki-roots: pure Rust TLS with bundled roots, no OpenSSL / native-tls /
    /// platform verifier, so it cross-compiles with `cargo ndk` and works on Android without system certs.
    pub struct UreqTransport {
        agent: ureq::Agent,
        /// The read timeout the agent was built with: ureq fixes its timeouts at build time, so this is
        /// the only place the effective value survives.
        read: Duration,
    }
    impl UreqTransport {
        pub fn new() -> Self {
            Self::with_timeouts(Duration::from_secs(20), Duration::from_secs(300))
        }
        /// The read timeout the agent was built with; ureq has no getter, so it is kept beside it.
        pub fn read_timeout(&self) -> Duration { self.read }
        /// `read` is the max silence between body chunks (reasoning models can think for minutes; SSE pings reset it).
        pub fn with_timeouts(connect: Duration, read: Duration) -> Self {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(connect)
                .timeout_read(read)
                .timeout_write(Duration::from_secs(60))
                .user_agent("reev-agent/0.1")
                .max_idle_connections_per_host(4)
                .no_delay(true)
                .build();
            Self { agent, read }
        }

        /// SSRF-guarded variant: DNS answers are verified against the services net_guard block list
        /// at resolve time (no check/connect race). Provider base URLs come from user/remote config,
        /// so the model stack uses this; fixed first-party endpoints keep their own plain clients.
        /// `config.allow_local` opts in intentional local providers (exact hosts/IPs from the user's
        /// own provider config).
        pub fn guarded_with(config: reev_services::net_guard::NetGuardConfig) -> Self {
            let agent = ureq::AgentBuilder::new()
                .resolver(reev_services::net_guard::GuardedResolver::with_config(config))
                .timeout_connect(Duration::from_secs(20))
                .timeout_read(Duration::from_secs(300))
                .timeout_write(Duration::from_secs(60))
                .user_agent("reev-agent/0.1")
                .max_idle_connections_per_host(4)
                .no_delay(true)
                .build();
            Self { agent, read: Duration::from_secs(300) }
        }

        /// Establish DNS + TCP + TLS to the provider host before the user's first
        /// send, so the first real request skips the handshake (the dominant share
        /// of first-token latency on a mobile network: typically 1 DNS + 2-3 RTTs
        /// of TCP/TLS before a single request byte leaves). Best-effort: any error
        /// is swallowed, the pool just stays cold. Call on session start and on
        /// app foreground. `probe_url` should be a cheap GET on the same origin as
        /// the API (e.g. its base URL); the response body is dropped unread.
        pub fn warm(&self, probe_url: &str) {
            if let Ok(resp) = self.agent.get(probe_url).call() {
                drop(resp);
            }
        }
    }
    impl Default for UreqTransport { fn default() -> Self { Self::new() } }

    impl HttpTransport for UreqTransport {
        fn read_timeout_ms(&self, _url: &str) -> Option<u64> {
            // ureq fixes timeouts at agent build time and offers no getter, so the value kept beside the
            // agent is the only truthful source; adaptive advice happens a layer above this transport.
            Some(self.read_timeout().as_millis() as u64)
        }
        fn post_stream(&self, req: &HttpRequest, on_chunk: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), TransportError> {
            let mut r = self.agent.post(req.url);
            for (k, v) in req.headers { r = r.set(k, v); }
            match r.send_bytes(req.body) {
                Ok(resp) => {
                    let mut rd = resp.into_reader();
                    let mut buf = [0u8; 8192];
                    loop {
                        match rd.read(&mut buf) {
                            Ok(0) => return Ok(()),
                            Ok(n) => if !on_chunk(&buf[..n]) { return Ok(()); },
                            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                            Err(e) => return Err(TransportError::Io(e.to_string())),
                        }
                    }
                }
                Err(ureq::Error::Status(status, resp)) => {
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
                    let retry_after = crate::retry::retry_after_from_headers(&|k| resp.header(k).map(String::from), now);
                    let mut body = String::new();
                    let _ = resp.into_reader().take(64 * 1024).read_to_string(&mut body);
                    Err(TransportError::Status { status, retry_after, body })
                }
                Err(ureq::Error::Transport(t)) => Err(TransportError::Io(t.to_string())),
            }
        }
    }
}

/// Conditional GET for catalog refresh (ETag aware). https only is enforced by the caller.
#[cfg(feature = "net")]
pub fn ureq_get(url: &str, etag: Option<&str>) -> Result<crate::directory::Fetched, String> {
    use std::io::Read;
    let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(15)).timeout(Duration::from_secs(30)).redirects(3).user_agent("reev-agent/0.1").build();
    let mut r = agent.get(url).set("Accept", "application/json");
    if let Some(e) = etag { r = r.set("If-None-Match", e); }
    match r.call() {
        Ok(resp) => {
            let et = resp.header("etag").map(String::from);
            let mut body = Vec::new();
            resp.into_reader().take(8 * 1024 * 1024).read_to_end(&mut body).map_err(|e| e.to_string())?;
            Ok(crate::directory::Fetched { status: 200, body, etag: et })
        }
        Err(ureq::Error::Status(304, _)) => Ok(crate::directory::Fetched { status: 304, body: vec![], etag: None }),
        Err(ureq::Error::Status(s, _)) => Ok(crate::directory::Fetched { status: s, body: vec![], etag: None }),
        Err(e) => Err(e.to_string()),
    }
}
