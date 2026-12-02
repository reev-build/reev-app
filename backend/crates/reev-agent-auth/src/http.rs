use crate::error::{AuthError, Result};
use crate::util::truncate;
use std::io::Read;
use std::time::Duration;

pub struct HttpResponse {
    pub status: u16,
    pub body: String,
    pub etag: Option<String>,
}

pub enum Body<'a> {
    None,
    Form(&'a [(&'a str, &'a str)]),
    Json(&'a serde_json::Value),
}

/// Thin blocking client (ureq + rustls/ring). No async runtime, no openssl.
#[derive(Clone)]
pub struct Http {
    agent: ureq::Agent,
    pub user_agent: String,
}

impl Default for Http {
    fn default() -> Self {
        Self::new("reev-agent-auth/0.1")
    }
}

impl Http {
    pub fn new(user_agent: &str) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(15))
            .timeout_read(Duration::from_secs(60))
            .redirects(0)
            .build();
        Http { agent, user_agent: user_agent.to_string() }
    }

    fn build(&self, method: &str, url: &str, headers: &[(&str, &str)]) -> ureq::Request {
        let mut r = self.agent.request(method, url).set("User-Agent", &self.user_agent);
        for (k, v) in headers {
            r = r.set(k, v);
        }
        r
    }

    #[allow(clippy::result_large_err)] // ureq::Error is the transport's own type; boxing breaks the callback shape
    fn send(&self, req: ureq::Request, body: Body) -> std::result::Result<ureq::Response, ureq::Error> {
        match body {
            Body::None => req.call(),
            Body::Form(f) => req.send_form(f),
            Body::Json(j) => req.set("Content-Type", "application/json").send_string(&j.to_string()),
        }
    }

    pub fn request(&self, method: &str, url: &str, headers: &[(&str, &str)], body: Body) -> Result<HttpResponse> {
        match self.send(self.build(method, url, headers), body) {
            Ok(r) => {
                let status = r.status();
                let etag = r.header("etag").map(String::from);
                let body = read_limited(r)?;
                Ok(HttpResponse { status, body, etag })
            }
            Err(ureq::Error::Status(status, r)) => {
                let etag = r.header("etag").map(String::from);
                let body = read_limited(r).unwrap_or_default();
                Ok(HttpResponse { status, body, etag })
            }
            Err(ureq::Error::Transport(t)) => Err(AuthError::Network(t.to_string())),
        }
    }

    /// Like `request` but a non-2xx status becomes `AuthError::Http`.
    pub fn request_ok(&self, method: &str, url: &str, headers: &[(&str, &str)], body: Body) -> Result<String> {
        let r = self.request(method, url, headers, body)?;
        if (200..300).contains(&r.status) {
            Ok(r.body)
        } else {
            Err(AuthError::Http { status: r.status, body: truncate(&r.body, 400) })
        }
    }

    pub fn json(&self, method: &str, url: &str, headers: &[(&str, &str)], body: Body) -> Result<serde_json::Value> {
        let b = self.request_ok(method, url, headers, body)?;
        serde_json::from_str(&b).map_err(|e| AuthError::Protocol(format!("json: {e}")))
    }

    /// Open a streaming response (SSE). Non-2xx returns the status and the (small) error body.
    pub fn open_stream(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        body: &serde_json::Value,
    ) -> Result<std::result::Result<Box<dyn Read + Send + Sync>, HttpResponse>> {
        match self.send(self.build("POST", url, headers), Body::Json(body)) {
            Ok(r) => Ok(Ok(r.into_reader())),
            Err(ureq::Error::Status(status, r)) => {
                let body = read_limited(r).unwrap_or_default();
                Ok(Err(HttpResponse { status, body, etag: None }))
            }
            Err(ureq::Error::Transport(t)) => Err(AuthError::Network(t.to_string())),
        }
    }
}

/// Read a response body up to 64 MiB (models.dev is ~7 MB and growing).
fn read_limited(r: ureq::Response) -> Result<String> {
    let mut s = String::new();
    r.into_reader().take(64 * 1024 * 1024).read_to_string(&mut s).map_err(|e| AuthError::Network(e.to_string()))?;
    Ok(s)
}
