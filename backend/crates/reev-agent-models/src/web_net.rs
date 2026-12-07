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
        /// `deadline` is the caller's stated bound for this request; `None` keeps the agent's own
        /// default. ureq applies a per-request timeout over the agent's, which is what makes the
        /// number in the tool contract real rather than decorative.
        fn fetch_once(&self, url: &str, max_bytes: usize, deadline: Option<Duration>) -> Result<(u16, Option<String>, String, Vec<u8>), String> {
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return Err(format!("unsupported URL scheme: {url}"));
            }
            let mut req = self.agent.get(url).set("Accept", "text/html,application/xhtml+xml,text/plain,application/json;q=0.9,*/*;q=0.5");
            if let Some(d) = deadline {
                req = req.timeout(d);
            }
            let r = req.call();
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

    impl UreqHttpClient {
        /// Same-host redirect following, under the same deadline on every hop.
        fn follow(&self, url: &str, max_bytes: usize, deadline: Option<Duration>) -> Result<HttpResponse, String> {
            let mut cur = url.to_string();
            for _ in 0..6 {
                let (status, loc, content_type, body) = self.fetch_once(&cur, max_bytes, deadline)?;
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

    impl HttpClient for UreqHttpClient {
        fn get_no_redirect(&self, url: &str, max_bytes: usize) -> Result<HttpResponse, String> {
            let (status, loc, content_type, body) = self.fetch_once(url, max_bytes, None)?;
            let redirect_location = if (300..400).contains(&status) { loc } else { None };
            Ok(HttpResponse { status, final_url: url.to_string(), content_type, body, redirect_location })
        }
        fn get_no_redirect_with_timeout(&self, url: &str, max_bytes: usize, timeout_ms: u64) -> Result<HttpResponse, String> {
            let (status, loc, content_type, body) = self.fetch_once(url, max_bytes, Some(Duration::from_millis(timeout_ms.max(1))))?;
            let redirect_location = if (300..400).contains(&status) { loc } else { None };
            Ok(HttpResponse { status, final_url: url.to_string(), content_type, body, redirect_location })
        }
        fn get(&self, url: &str, max_bytes: usize) -> Result<HttpResponse, String> {
            self.follow(url, max_bytes, None)
        }
        fn get_with_timeout(&self, url: &str, max_bytes: usize, timeout_ms: u64) -> Result<HttpResponse, String> {
            self.follow(url, max_bytes, Some(Duration::from_millis(timeout_ms.max(1))))
        }
    }


    #[cfg(test)]
    mod tests {
        use super::*;
        use std::io::{Read, Write};
        use std::net::TcpListener;

        /// The deadline the tool states is only real if the client enforces it. A server that
        /// accepts and never answers must be cut off at the deadline, not at the agent's own
        /// 30-second default.
        #[test]
        fn a_slow_server_is_cut_off_at_the_deadline() {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = l.local_addr().unwrap().port();
            std::thread::spawn(move || {
                if let Ok((mut s, _)) = l.accept() {
                    let mut b = [0u8; 2048];
                    let _ = s.read(&mut b);
                    std::thread::sleep(Duration::from_secs(2));
                    let _ = s.write_all(b"");
                }
            });
            let c = UreqHttpClient::new();
            let started = std::time::Instant::now();
            let r = c.get_with_timeout(&format!("http://127.0.0.1:{port}/slow"), 1024, 200);
            let took = started.elapsed();
            assert!(r.is_err(), "a server that never answers must fail rather than hang: {r:?}");
            assert!(took < Duration::from_millis(1000), "the stated 200 ms deadline must end it, not the agent's own default: took {took:?}");
        }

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
        // Log the real error before ChainSearch drops it for the fallback's: on device the chain
        // otherwise reports only the last provider's failure.
        self.search_inner(query, allowed, blocked).map_err(|e| {
            let qlog: String = query.chars().take(80).collect();
            log::info!(target: "REEV", "REEV_SEARCH native q={qlog:?} error: {e}");
            e
        })
    }
}
impl NativeWebSearch {
    fn search_inner(&self, query: &str, allowed: &[String], blocked: &[String]) -> Result<Vec<SearchHit>, String> {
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

/// Provider-independent WebSearch: DuckDuckGo's public HTML endpoint through the app's own
/// (egress-guarded) HTTP client. Sits behind the provider-native search in a ChainSearch so
/// WebSearch works on OpenAI-compatible providers too (device sweep item G).
pub struct HtmlFallbackSearch<C: reev_agent_tools::web::HttpClient> {
    pub http: Arc<C>,
}

impl<C: reev_agent_tools::web::HttpClient> reev_agent_tools::web::SearchProvider for HtmlFallbackSearch<C> {
    fn search(&self, query: &str, _allowed: &[String], _blocked: &[String]) -> Result<Vec<reev_agent_tools::web::SearchHit>, String> {
        let url = format!("https://html.duckduckgo.com/html/?q={}", url_encode(query));
        let qlog: String = query.chars().take(80).collect();
        let resp = match self.http.get(&url, 2 * 1024 * 1024) {
            Ok(r) => r,
            Err(e) => {
                // Device-debug marker on the failure path too: an egress-guard deny, DNS or TLS
                // error used to return silently here, so logcat showed no REEV_SEARCH line at all
                // and the model only saw a bare "network restrictions" message.
                log::info!(target: "REEV", "REEV_SEARCH fallback q={qlog:?} error: {e}");
                return Err(format!("fallback search failed: {e}"));
            }
        };
        if resp.status >= 400 {
            log::info!(target: "REEV", "REEV_SEARCH fallback q={qlog:?} HTTP {}", resp.status);
            return Err(format!("fallback search HTTP {}", resp.status));
        }
        let html = String::from_utf8_lossy(&resp.body).into_owned();
        let hits = parse_ddg_results(&html);
        // Device-debug marker: lets the shell agent tell "the fallback queried and parsed N hits"
        // apart from "the model later chose WebFetch on its own" from logcat alone.
        log::info!(target: "REEV", "REEV_SEARCH fallback q={qlog:?} status={} bytes={} hits={}", resp.status, html.len(), hits.len());
        if hits.is_empty() {
            // DDG answers bot-looking clients with a 200 anomaly/challenge page that parses to zero
            // hits; an empty Ok masquerades as "No results found." and the model then fetches random
            // pages instead. Surface it as a soft error with the diagnostics.
            return Err(format!(
                "fallback parsed 0 results (HTTP {}, {} bytes) - likely an anti-bot or regional page, not a real empty result; retry or use WebFetch on a known URL",
                resp.status,
                html.len()
            ));
        }
        Ok(hits)
    }
}

fn url_encode(q: &str) -> String {
    let mut out = String::new();
    for b in q.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() + 1 && i + 2 <= b.len() - 1 + 1 {
            if i + 2 < b.len() + 1 && i + 2 <= b.len() {
                let hex = std::str::from_utf8(&b[i + 1..(i + 3).min(b.len())]).unwrap_or("");
                if hex.len() == 2 {
                    if let Ok(v) = u8::from_str_radix(hex, 16) {
                        out.push(v);
                        i += 3;
                        continue;
                    }
                }
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#x27;", "'").replace("&#39;", "'").replace("&nbsp;", " ")
}

/// Parse the DuckDuckGo HTML result page: <a class="result__a" href="//duckduckgo.com/l/?uddg=<enc>">
/// plus the following result__snippet. Result links are uddg-wrapped; ads and internal links drop out.
pub fn parse_ddg_results(html: &str) -> Vec<reev_agent_tools::web::SearchHit> {
    let mut hits: Vec<reev_agent_tools::web::SearchHit> = vec![];
    for chunk in html.split("result__a").skip(1) {
        let Some(href_start) = chunk.find("href=\"") else { continue };
        let rest = &chunk[href_start + 6..];
        let Some(href_end) = rest.find('"') else { continue };
        let href = &rest[..href_end];
        let Some((_, q)) = href.split_once("uddg=") else { continue };
        let enc = q.split('&').next().unwrap_or("");
        let url = url_decode(&enc.replace("&amp;", "&"));
        if url.is_empty() || url.contains("duckduckgo.com") {
            continue;
        }
        if hits.iter().any(|h| h.url == url) {
            continue;
        }
        let title = rest[href_end + 1..].find('>').map(|t| &rest[href_end + 1..][t + 1..]).unwrap_or("");
        let title = strip_tags(title.split("</a>").next().unwrap_or(title)).trim().to_string();
        let snippet = chunk
            .find("result__snippet")
            .and_then(|i| chunk[i..].find('>').map(|t| &chunk[i + t + 1..]))
            .map(|r| strip_tags(r.split("</a>").next().unwrap_or(r)).trim().to_string())
            .unwrap_or_default();
        hits.push(reev_agent_tools::web::SearchHit { title: if title.is_empty() { url.clone() } else { title }, url, snippet });
        if hits.len() >= 20 {
            break;
        }
    }
    hits
}

#[cfg(test)]
mod fallback_tests {
    use super::*;

    #[test]
    fn parses_ddg_html() {
        let html = r#"<div class="result"><a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.com%2Fdocs%3Fa%3D1%26b%3D2&amp;rut=abc">Example &amp; Docs</a><a class="result__snippet" href="x">Some snippet &lt;text&gt; here</a></div><div class="result"><a class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fsecond.example%2F">Second</a></div>"#;
        let hits = parse_ddg_results(html);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].url, "https://example.com/docs?a=1&b=2");
        assert_eq!(hits[0].title, "Example & Docs");
        assert_eq!(hits[0].snippet, "Some snippet <text> here");
        assert_eq!(hits[1].url, "https://second.example/");
    }

    #[test]
    fn url_codec_roundtrip() {
        assert_eq!(url_encode("a b/c?d=e&f"), "a+b%2Fc%3Fd%3De%26f");
        assert_eq!(url_decode("https%3A%2F%2Fa.com%2Fx%3Fa%3D1%26b%3D2"), "https://a.com/x?a=1&b=2");
    }

    struct StubHttp(&'static str, u16);
    impl reev_agent_tools::web::HttpClient for StubHttp {
        fn get(&self, url: &str, _: usize) -> Result<reev_agent_tools::web::HttpResponse, String> {
            Ok(reev_agent_tools::web::HttpResponse { status: self.1, final_url: url.to_string(), content_type: "text/html".into(), body: self.0.as_bytes().to_vec(), redirect_location: None })
        }
    }

    struct FailHttp(&'static str);
    impl reev_agent_tools::web::HttpClient for FailHttp {
        fn get(&self, _: &str, _: usize) -> Result<reev_agent_tools::web::HttpResponse, String> {
            Err(self.0.to_string())
        }
    }

    #[test]
    fn transport_error_is_returned_verbatim() {
        // Device (894ebcf): the egress guard denied html.duckduckgo.com and the model only saw a
        // paraphrase; the fallback must return the guard's real error text so the cause is visible.
        let s = HtmlFallbackSearch { http: std::sync::Arc::new(FailHttp("egress blocked: host 'html.duckduckgo.com' is not on the allowlist (default-deny)")) };
        let e = reev_agent_tools::web::SearchProvider::search(&s, "flutter", &[], &[]).unwrap_err();
        assert!(e.contains("egress blocked: host 'html.duckduckgo.com'"), "{e}");
    }

    #[test]
    fn anomaly_page_is_a_soft_error_not_an_empty_ok() {
        // DDG answers bot-looking clients with a 200 challenge page that parses to zero hits;
        // it must surface as an error, not as a misleading "No results found."
        let s = HtmlFallbackSearch { http: std::sync::Arc::new(StubHttp("<html><body>anomaly</body></html>", 200)) };
        let e = reev_agent_tools::web::SearchProvider::search(&s, "flutter", &[], &[]).unwrap_err();
        assert!(e.contains("0 results"), "{e}");
    }

    #[test]
    fn result_page_returns_hits() {
        let html = r#"<a class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.com%2F">Example</a>"#;
        let s = HtmlFallbackSearch { http: std::sync::Arc::new(StubHttp(html, 200)) };
        let hits = reev_agent_tools::web::SearchProvider::search(&s, "flutter", &[], &[]).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].url, "https://example.com/");
    }
}
