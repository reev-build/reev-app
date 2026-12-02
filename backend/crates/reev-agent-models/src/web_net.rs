//! Network backends for the tools track: `UreqHttpClient` (WebFetch) and `NativeWebSearch` (WebSearch).
//! Same ureq + rustls(ring) stack as the model clients; no Node, no OpenSSL.
use crate::auth::AuthSource;
use crate::transport::{HttpRequest, HttpTransport, TransportError};
use crate::types::*;
use reev_agent_tools::web::{HttpClient, HttpResponse, SearchHit, SearchProvider};
use serde_json::{json, Value};
use std::sync::Arc;

#[cfg(feature = "net")]
pub use fetch::UreqHttpClient;

#[cfg(feature = "net")]
mod fetch {
    use super::*;
    use std::io::Read;
    use std::time::Duration;

    /// ureq DNS resolver that vets every resolved address with the egress policy. ureq connects only to the
    /// addresses returned here, so a name that resolves to loopback/private/metadata space (including DNS
    /// rebinding between check and connect) never gets a socket: enforcement is pre-flight, not after the fact.
    struct GuardedResolver {
        policy: Arc<reev_agent_tools::egress::EgressPolicy>,
    }
    impl ureq::Resolver for GuardedResolver {
        fn resolve(&self, netloc: &str) -> std::io::Result<Vec<std::net::SocketAddr>> {
            use std::net::ToSocketAddrs;
            let all: Vec<std::net::SocketAddr> = netloc.to_socket_addrs()?.collect();
            let ok: Vec<std::net::SocketAddr> = all.iter().copied().filter(|a| self.policy.check_ip(a.ip()).is_ok()).collect();
            if ok.is_empty() {
                return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, format!("egress blocked: {netloc} resolves only to blocked addresses")));
            }
            Ok(ok)
        }
    }

    /// GET over ureq. `get_no_redirect` never follows a redirect (the egress guard vets each hop);
    /// `get` keeps the legacy same-host-only following. `with_policy` installs the guarded resolver.
    pub struct UreqHttpClient {
        agent: ureq::Agent,
    }
    impl UreqHttpClient {
        pub fn new() -> Self {
            Self::build(None)
        }
        pub fn with_policy(policy: Arc<reev_agent_tools::egress::EgressPolicy>) -> Self {
            Self::build(Some(policy))
        }
        fn build(policy: Option<Arc<reev_agent_tools::egress::EgressPolicy>>) -> Self {
            let mut b = ureq::AgentBuilder::new().redirects(0).timeout_connect(Duration::from_secs(15)).timeout(Duration::from_secs(30)).user_agent("Mozilla/5.0 (Linux; Android) REEV/0.1");
            if let Some(policy) = policy {
                b = b.resolver(GuardedResolver { policy });
            }
            Self { agent: b.build() }
        }
        fn fetch_once(&self, url: &str, max_bytes: usize) -> Result<(u16, Option<String>, String, Vec<u8>), String> {
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return Err(format!("unsupported URL scheme: {url}"));
            }
            let r = self.agent.get(url).set("Accept", "text/html,application/xhtml+xml,text/plain,application/json;q=0.9,*/*;q=0.5").call();
            let resp = match r {
                Ok(r) => r,
                Err(ureq::Error::Status(_, r)) => r,
                Err(e) => return Err(e.to_string()),
            };
            let status = resp.status();
            let loc = resp.header("location").map(str::to_string);
            let ct = resp.header("content-type").unwrap_or("").to_string();
            let mut body = Vec::new();
            if !(300..400).contains(&status) {
                resp.into_reader().take(max_bytes as u64).read_to_end(&mut body).map_err(|e| e.to_string())?;
            }
            Ok((status, loc, ct, body))
        }
    }
    impl Default for UreqHttpClient { fn default() -> Self { Self::new() } }

    pub(crate) fn host(u: &str) -> String {
        u.split("://").nth(1).unwrap_or("").split(['/', '?', '#']).next().unwrap_or("").rsplit('@').next().unwrap_or("").to_lowercase()
    }
    pub(crate) fn resolve(base: &str, loc: &str) -> String {
        if loc.contains("://") { return loc.to_string(); }
        let scheme = base.split("://").next().unwrap_or("https");
        let origin = format!("{scheme}://{}", base.split("://").nth(1).unwrap_or("").split(['/', '?', '#']).next().unwrap_or(""));
        if let Some(r) = loc.strip_prefix("//") { return format!("{scheme}://{r}"); }
        if loc.starts_with('/') { return format!("{origin}{loc}"); }
        let path = base.split(['?', '#']).next().unwrap_or(base);
        let dir = path.rsplit_once('/').map(|x| x.0).filter(|d| d.len() > scheme.len() + 3).unwrap_or(&origin);
        format!("{dir}/{loc}")
    }

    impl HttpClient for UreqHttpClient {
        fn get_no_redirect(&self, url: &str, max_bytes: usize) -> Result<HttpResponse, String> {
            let (status, loc, content_type, body) = self.fetch_once(url, max_bytes)?;
            let redirect_location = if (300..400).contains(&status) { loc } else { None };
            Ok(HttpResponse { status, final_url: url.to_string(), content_type, body, redirect_location })
        }
        fn get(&self, url: &str, max_bytes: usize) -> Result<HttpResponse, String> {
            let mut cur = url.to_string();
            for _ in 0..6 {
                let (status, loc, content_type, body) = self.fetch_once(&cur, max_bytes)?;
                if (301..=308).contains(&status) {
                    if let Some(loc) = loc {
                        let next = resolve(&cur, &loc);
                        if host(&next) != host(&cur) {
                            return Ok(HttpResponse { status, final_url: next, content_type: String::new(), body: vec![], redirect_location: None });
                        }
                        cur = next;
                        continue;
                    }
                }
                return Ok(HttpResponse { status, final_url: cur, content_type, body, redirect_location: None });
            }
            Err("too many redirects".into())
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::io::{Read, Write};
        use std::net::TcpListener;

        fn serve(resp: &'static str) -> u16 {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = l.local_addr().unwrap().port();
            std::thread::spawn(move || {
                if let Ok((mut s, _)) = l.accept() {
                    let mut b = [0u8; 2048];
                    let _ = s.read(&mut b);
                    let _ = s.write_all(resp.as_bytes());
                }
            });
            port
        }

        #[test]
        fn no_redirect_returns_location_and_does_not_follow() {
            let port = serve("HTTP/1.1 302 Found\r\nLocation: http://169.254.169.254/latest\r\nContent-Length: 0\r\n\r\n");
            let c = UreqHttpClient::new();
            let r = c.get_no_redirect(&format!("http://127.0.0.1:{port}/"), 1000).unwrap();
            assert_eq!(r.status, 302);
            assert_eq!(r.redirect_location.as_deref(), Some("http://169.254.169.254/latest"));
            assert!(r.body.is_empty());
        }

        #[test]
        fn guarded_resolver_blocks_loopback_before_connect() {
            let port = serve("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi");
            let policy = Arc::new(reev_agent_tools::egress::EgressPolicy::new());
            let c = UreqHttpClient::with_policy(policy);
            let e = c.get_no_redirect(&format!("http://127.0.0.1:{port}/"), 1000).unwrap_err();
            assert!(e.contains("egress blocked") || e.to_lowercase().contains("blocked"), "{e}");
        }
    }
}

type Resolver = dyn Fn() -> Result<(ModelEndpoint, Arc<dyn AuthSource>), ModelError> + Send + Sync;

/// Provider-native WebSearch, as the original CLI does it: an internal non-streaming request to the selected
/// Anthropic-compatible provider (z.ai, bigmodel.cn, deepseek.com, ...) with the `web_search_20250305` server tool.
pub struct NativeWebSearch {
    transport: Arc<dyn HttpTransport>,
    resolver: Box<Resolver>,
    pub max_uses: u32,
}
impl NativeWebSearch {
    pub fn new(transport: Arc<dyn HttpTransport>, resolver: Box<Resolver>) -> Self { Self { transport, resolver, max_uses: 8 } }

    pub fn request_body(model: &str, query: &str, allowed: &[String], blocked: &[String], max_uses: u32) -> Value {
        let mut tool = json!({"type":"web_search_20250305","name":"web_search","max_uses":max_uses});
        if !allowed.is_empty() { tool["allowed_domains"] = json!(allowed); }
        if !blocked.is_empty() { tool["blocked_domains"] = json!(blocked); }
        json!({"model":model,"max_tokens":4096,"stream":false,"tools":[tool],
               "messages":[{"role":"user","content":format!("Perform a web search for the query: {query}")}]})
    }

    pub fn parse_hits(resp: &Value) -> Result<Vec<SearchHit>, String> {
        let mut hits: Vec<SearchHit> = vec![];
        let mut cited: Vec<(String, String)> = vec![];
        for b in resp["content"].as_array().into_iter().flatten() {
            match b["type"].as_str() {
                Some("web_search_tool_result") => {
                    if let Some(code) = b["content"]["error_code"].as_str() { return Err(format!("web search error: {code}")); }
                    for r in b["content"].as_array().into_iter().flatten() {
                        let url = r["url"].as_str().unwrap_or("");
                        if url.is_empty() || hits.iter().any(|h| h.url == url) { continue; }
                        hits.push(SearchHit { title: r["title"].as_str().unwrap_or(url).into(), url: url.into(), snippet: r["page_age"].as_str().map(|a| format!("(age: {a})")).unwrap_or_default() });
                    }
                }
                Some("text") => for c in b["citations"].as_array().into_iter().flatten() {
                    if let (Some(u), Some(t)) = (c["url"].as_str(), c["cited_text"].as_str()) { cited.push((u.into(), t.into())); }
                },
                _ => {}
            }
        }
        for h in hits.iter_mut() {
            if let Some((_, t)) = cited.iter().find(|(u, _)| *u == h.url) { h.snippet = t.chars().take(300).collect(); }
        }
        hits.truncate(20);
        Ok(hits)
    }
}
impl SearchProvider for NativeWebSearch {
    fn search(&self, query: &str, allowed: &[String], blocked: &[String]) -> Result<Vec<SearchHit>, String> {
        let (ep, auth) = (self.resolver)().map_err(|e| e.to_string())?;
        if ep.api_type != ApiType::AnthropicMessages { return Err("WebSearch needs an Anthropic-compatible provider (z.ai, bigmodel.cn, deepseek.com)".into()); }
        let body = serde_json::to_vec(&Self::request_body(&ep.model_id, query, allowed, blocked, self.max_uses)).map_err(|e| e.to_string())?;
        let mut headers = vec![("content-type".to_string(), "application/json".to_string())];
        headers.extend(auth.headers(ep.api_type).map_err(|e| e.to_string())?);
        headers.extend(ep.headers.clone());
        let url = crate::anthropic::messages_url(&ep.base_url);
        let mut out = Vec::new();
        self.transport.post_stream(&HttpRequest { url: &url, headers: &headers, body: &body }, &mut |c| { out.extend_from_slice(c); true }).map_err(|e| match e {
            TransportError::Status { status, body, .. } => format!("HTTP {status}: {}", crate::retry::extract_message(&body)),
            TransportError::Io(m) => m,
        })?;
        let v: Value = serde_json::from_slice(&out).map_err(|e| format!("bad response: {e}"))?;
        Self::parse_hits(&v)
    }
}

#[cfg(all(test, feature = "net"))]
mod tests {
    use super::*;
    use super::fetch::{host, resolve};
    #[test]
    fn url_helpers() {
        assert_eq!(resolve("https://a.com/x/y?q=1", "/z"), "https://a.com/z");
        assert_eq!(resolve("https://a.com/x/y", "z"), "https://a.com/x/z");
        assert_eq!(resolve("https://a.com", "z"), "https://a.com/z");
        assert_eq!(resolve("https://a.com/x", "//b.com/p"), "https://b.com/p");
        assert_eq!(host("https://U:p@A.com:8080/x"), "a.com:8080");
    }
    #[test]
    fn parse_search_response() {
        let r = json!({"content":[
            {"type":"text","text":"x"},
            {"type":"web_search_tool_result","tool_use_id":"s","content":[{"type":"web_search_result","title":"عنوان","url":"https://a.com","page_age":"2d"},{"type":"web_search_result","title":"B","url":"https://b.com"},{"type":"web_search_result","title":"dup","url":"https://a.com"}]},
            {"type":"text","text":"y","citations":[{"type":"web_search_result_location","url":"https://b.com","cited_text":"بعض النص"}]}]});
        let h = NativeWebSearch::parse_hits(&r).unwrap();
        assert_eq!(h.len(), 2);
        assert_eq!(h[0].title, "عنوان");
        assert_eq!(h[1].snippet, "بعض النص");
        assert!(NativeWebSearch::parse_hits(&json!({"content":[{"type":"web_search_tool_result","content":{"type":"web_search_tool_result_error","error_code":"max_uses_exceeded"}}]})).is_err());
    }
}
