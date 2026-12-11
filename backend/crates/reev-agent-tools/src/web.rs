//! WebFetch / WebSearch. No HTTP stack is linked here (keeps the crate Android-safe and TLS-free): the host
//! injects an `HttpClient` / `SearchProvider`. Includes SSRF guard and HTML -> text conversion.
use crate::{str_arg, Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Value};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq)]
pub struct HttpResponse {
    pub status: u16,
    pub final_url: String,
    pub content_type: String,
    pub body: Vec<u8>,
    /// When the client honors `get_no_redirect`: the Location target of a 3xx response.
    /// Clients that only follow redirects leave this None.
    pub redirect_location: Option<String>,
}

pub trait HttpClient: Send + Sync {
    /// GET following redirects; the implementation enforces `max_bytes` and a timeout.
    fn get(&self, url: &str, max_bytes: usize) -> Result<HttpResponse, String>;
    /// GET without following redirects; a 3xx response carries `redirect_location`.
    /// Default falls back to `get` (redirects followed internally); the egress guard then
    /// can only verify `final_url` after the fact and refuses disallowed content.
    fn get_no_redirect(&self, url: &str, max_bytes: usize) -> Result<HttpResponse, String> {
        self.get(url, max_bytes)
    }

    /// GET with an explicit deadline. Implementations that can honour it should; the default keeps
    /// the existing behaviour rather than pretending to enforce a number the client ignores. The
    /// deadline is stated in the tool contract so a model can see it before it calls.
    fn get_with_timeout(&self, url: &str, max_bytes: usize, _timeout_ms: u64) -> Result<HttpResponse, String> {
        self.get(url, max_bytes)
    }

    /// GET without following redirects, under an explicit deadline. The egress guard walks redirects
    /// itself, so it needs this to hand the remaining time to the client on every hop; without it the
    /// deadline stops at the wrapper and the socket runs on the client's own default.
    fn get_no_redirect_with_timeout(&self, url: &str, max_bytes: usize, _timeout_ms: u64) -> Result<HttpResponse, String> {
        self.get_no_redirect(url, max_bytes)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

pub trait SearchProvider: Send + Sync {
    fn search(&self, query: &str, allowed_domains: &[String], blocked_domains: &[String]) -> Result<Vec<SearchHit>, String>;
}

/// Try each provider in order; the first that answers wins. The provider-native search
/// errors out on non-Anthropic endpoints, so an HTML fallback behind it keeps WebSearch
/// working on any provider. A successful-but-empty answer is respected (no need to ask
/// the next provider).
pub struct ChainSearch {
    pub providers: Vec<Arc<dyn SearchProvider>>,
}
impl SearchProvider for ChainSearch {
    fn search(&self, query: &str, allowed_domains: &[String], blocked_domains: &[String]) -> Result<Vec<SearchHit>, String> {
        let mut last_err = String::from("no search providers");
        for p in &self.providers {
            match p.search(query, allowed_domains, blocked_domains) {
                Ok(hits) => return Ok(hits),
                Err(e) => last_err = e,
            }
        }
        Err(last_err)
    }
}

pub const MAX_FETCH_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_FETCH_CHARS: usize = 100_000;
/// The ceiling the contract declares for this tool's reply, in BYTES. The cap above is in
/// CHARACTERS, and a character is up to 4 bytes in UTF-8 (2 for Arabic), so a byte ceiling equal
/// to the character cap silently halves an Arabic page while leaving an English one whole. This is
/// the true worst case for a two-byte script, and `the_declared_ceiling_covers_the_worst_case`
/// holds it to the contract so the two numbers cannot drift apart.
pub const DECLARED_MAX_OUTPUT_BYTES: usize = 2 * MAX_FETCH_CHARS;
/// Stated in the contract and handed to the client, so the number a model sees is the number the
/// fetch is actually bounded by.
pub const FETCH_TIMEOUT_MS: u64 = 60_000;

pub fn host_of(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or(url);
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let auth = auth.rsplit('@').next().unwrap_or(auth);
    if let Some(v6) = auth.strip_prefix('[') {
        return v6.split(']').next().unwrap_or("").to_lowercase();
    }
    auth.split(':').next().unwrap_or("").to_lowercase()
}

/// Loopback, private, link-local, `.local`/`.internal` hosts.
pub fn is_private_host(h: &str) -> bool {
    if h.is_empty() || h == "localhost" || h.ends_with(".localhost") || h.ends_with(".local") || h.ends_with(".internal") {
        return true;
    }
    if h == "::1" || h == "::" || h.starts_with("fe80:") || h.starts_with("fc") && h.contains(':') || h.starts_with("fd") && h.contains(':') {
        return true;
    }
    if let Some(rest) = h.strip_prefix("::ffff:") {
        return is_private_host(rest);
    }
    let p: Vec<&str> = h.split('.').collect();
    if p.len() == 4 && p.iter().all(|x| x.parse::<u8>().is_ok()) {
        let o: Vec<u8> = p.iter().map(|x| x.parse().unwrap()).collect();
        return o[0] == 10
            || o[0] == 127
            || o[0] == 0
            || (o[0] == 172 && (16..=31).contains(&o[1]))
            || (o[0] == 192 && o[1] == 168)
            || (o[0] == 169 && o[1] == 254)
            || (o[0] == 100 && (64..=127).contains(&o[1]));
    }
    // decimal / hex integer IPs
    if h.parse::<u64>().is_ok() || h.starts_with("0x") {
        return true;
    }
    false
}

fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        if let Some(j) = tail.find(';').filter(|j| *j <= 10) {
            let ent = &tail[1..j];
            let rep = match ent {
                "amp" => Some("&".to_string()),
                "lt" => Some("<".into()),
                "gt" => Some(">".into()),
                "quot" => Some("\"".into()),
                "apos" | "#39" => Some("'".into()),
                "nbsp" => Some(" ".into()),
                e if e.starts_with("#x") || e.starts_with("#X") => u32::from_str_radix(&e[2..], 16).ok().and_then(char::from_u32).map(|c| c.to_string()),
                e if e.starts_with('#') => e[1..].parse::<u32>().ok().and_then(char::from_u32).map(|c| c.to_string()),
                _ => None,
            };
            if let Some(r) = rep {
                out.push_str(&r);
                rest = &tail[j + 1..];
                continue;
            }
        }
        out.push('&');
        rest = &tail[1..];
    }
    out.push_str(rest);
    out
}

/// Small HTML -> markdown-ish text: drops script/style/head, keeps headings, list items, links, paragraphs.
/// How many distinct link destinations the footer lists. Every link in the body is rendered as its
/// text alone: inlining `[text](href)` costs the caller a full URL per link, and a link-heavy article
/// (Wikipedia: ~1,300 citations) grew to 184k chars, past the fetch cap, so the model paid for a
/// truncated page. The footer keeps the destinations at a bounded, predictable cost.
pub const LINK_FOOTER_MAX: usize = 20;

/// Above this many distinct destinations the list is not worth its tokens: a page with hundreds of
/// links has chrome or citation noise, and twenty of them out of context are worth less than the
/// count. One line then, no list.
pub const LINK_LIST_LIMIT: usize = 40;

pub fn html_to_text(html: &str) -> String {
    html_to_text_opts(html, LINK_FOOTER_MAX)
}

fn html_to_text_opts(html: &str, footer_max: usize) -> String {
    let mut out = String::new();
    // Destinations in first-appearance order, de-duplicated on a normalised key (fragment and a
    // trailing slash dropped) because the same citation URL repeating is the common case.
    let mut links: Vec<String> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let cs: Vec<char> = html.chars().collect();
    let mut i = 0;
    let mut skip: Option<String> = None;
    let mut href_stack: Vec<Option<String>> = vec![];
    while i < cs.len() {
        if cs[i] == '<' {
            // comment
            if cs[i..].iter().take(4).collect::<String>() == "<!--" {
                let rest: String = cs[i..].iter().collect();
                i += rest.find("-->").map(|p| rest[..p].chars().count() + 3).unwrap_or(cs.len() - i);
                continue;
            }
            let mut j = i + 1;
            let mut q: Option<char> = None;
            while j < cs.len() {
                match (q, cs[j]) {
                    (None, '>') => break,
                    (None, c @ ('"' | '\'')) => q = Some(c),
                    (Some(c), d) if c == d => q = None,
                    _ => {}
                }
                j += 1;
            }
            let tag: String = cs[i + 1..j.min(cs.len())].iter().collect();
            i = j + 1;
            let closing = tag.starts_with('/');
            let name: String = tag.trim_start_matches('/').chars().take_while(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
            if let Some(s) = &skip {
                if closing && *s == name {
                    skip = None;
                }
                continue;
            }
            if !closing && matches!(name.as_str(), "script" | "style" | "head" | "noscript" | "svg" | "template") && !tag.ends_with('/') {
                skip = Some(name);
                continue;
            }
            match (name.as_str(), closing) {
                ("br", _) => out.push('\n'),
                ("p" | "div" | "section" | "article" | "tr" | "ul" | "ol" | "table" | "blockquote" | "pre" | "header" | "footer" | "main" | "nav", _) => out.push_str("\n\n"),
                ("h1" | "h2" | "h3" | "h4" | "h5" | "h6", false) => {
                    out.push_str("\n\n");
                    out.push_str(&"#".repeat(name[1..].parse().unwrap_or(1)));
                    out.push(' ');
                }
                ("h1" | "h2" | "h3" | "h4" | "h5" | "h6", true) => out.push_str("\n\n"),
                ("li", false) => out.push_str("\n- "),
                ("a", false) => {
                    let href = tag.split("href=").nth(1).and_then(|r| {
                        let r = r.trim_start();
                        let qc = r.chars().next()?;
                        if qc == '"' || qc == '\'' {
                            r[1..].split(qc).next().map(str::to_string)
                        } else {
                            r.split(|c: char| c.is_whitespace() || c == '>').next().map(str::to_string)
                        }
                    });
                    href_stack.push(href);
                }
                ("a", true) => {
                    if let Some(Some(h)) = href_stack.pop() {
                        let h = decode_entities(&h);
                        if footer_max > 0 && (h.starts_with("http://") || h.starts_with("https://")) {
                            let key = link_key(&h);
                            if seen.insert(key) {
                                links.push(h);
                            }
                        }
                    }
                }
                _ => {}
            }
            continue;
        }
        if skip.is_none() {
            let mut j = i;
            while j < cs.len() && cs[j] != '<' {
                j += 1;
            }
            let chunk: String = cs[i..j].iter().collect();
            out.push_str(&decode_entities(&chunk));
            i = j;
        } else {
            i += 1;
        }
    }
    // normalise whitespace per line, collapse blank runs
    let mut lines: Vec<String> = vec![];
    for l in out.lines() {
        let l = l.split_whitespace().collect::<Vec<_>>().join(" ");
        if l.is_empty() && lines.last().map(|x| x.is_empty()).unwrap_or(true) {
            continue;
        }
        lines.push(l);
    }
    let mut text = lines.join("\n").trim().to_string();
    if footer_max > 0 && !links.is_empty() {
        if links.len() > LINK_LIST_LIMIT {
            text.push_str(&format!(
                "\n\nLinks: {} distinct destinations, not listed.",
                links.len()
            ));
        } else {
            text.push_str(&format!(
                "\n\nLinks ({} of {}):",
                links.len().min(footer_max),
                links.len()
            ));
            for l in links.iter().take(footer_max) {
                text.push_str(&format!("\n- {l}"));
            }
        }
    }
    text
}

/// Key used to tell two link destinations apart. Fragment dropped, one trailing slash dropped, and
/// the scheme/host lowercased; the path keeps its case because paths are case-sensitive.
fn link_key(href: &str) -> String {
    let no_frag = href.split('#').next().unwrap_or(href);
    let no_slash = no_frag.strip_suffix('/').unwrap_or(no_frag);
    match no_slash.split_once("://") {
        Some((scheme, rest)) => {
            let (host, path) = match rest.split_once('/') {
                Some((h, p)) => (h, format!("/{p}")),
                None => (rest, String::new()),
            };
            format!("{}://{}{}", scheme.to_lowercase(), host.to_lowercase(), path)
        }
        None => no_slash.to_string(),
    }
}

/// Tracking parameters change nothing about the content, but they make one page look like a
/// different URL to every cache, log and dedupe. Strip them from what we fetch, keep everything else.
fn without_tracking(url: &str) -> String {
    let Some(q) = url.find('?') else { return url.to_string() };
    let (head, rest) = url.split_at(q + 1);
    let (query, frag) = match rest.find('#') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    let kept: Vec<&str> = query
        .split('&')
        .filter(|p| !p.is_empty())
        .filter(|p| {
            let name = p.split('=').next().unwrap_or("").to_lowercase();
            !TRACKING.iter().any(|t| name.starts_with(t))
        })
        .collect();
    if kept.is_empty() {
        format!("{}{}", head.trim_end_matches('?'), frag)
    } else {
        format!("{}{}{}", head, kept.join("&"), frag)
    }
}

/// What the model should do about a status code, and the stable code it can branch on. A bare
/// "HTTP 404" makes it retry the same URL; a code alone tells a caller what happened but not a model,
/// so each class carries the move as well. Classes are split only where the move differs: 401 and 403
/// both mean "not this fetch", but only one of them is a wall, and 404 and 429 are different actions
/// entirely.
fn status_failure(status: u16) -> (&'static str, &'static str) {
    match status {
        401 => ("webfetch_needs_sign_in", "the page needs a sign-in this fetch does not have: use the site's own tool, gh, or an authenticated MCP tool instead of retrying this URL"),
        403 => ("webfetch_blocked", "the site refused this request and is treating us as an automated client: another source is the way in, or the site's own API if it has one. Fetching the same URL again will not change that"),
        404 | 410 => ("webfetch_not_found", "the page does not exist at that URL: check the path, or search for where it moved"),
        429 => ("webfetch_rate_limited", "the site is rate-limiting this client: wait a minute or two before retrying, or use another source"),
        500..=599 => ("webfetch_server_error", "the site failed to serve the page: one retry may work, otherwise use another source"),
        400..=499 => ("webfetch_http_error", "the request was rejected: check the URL and its parameters before retrying"),
        _ => ("webfetch_http_error", "the fetch did not return usable content: try another URL"),
    }
}

/// Same idea for transport failures: the string comes from the HTTP client, so it is classified
/// rather than trusted, and every class says what to do next.
fn transport_failure(err: &str) -> (&'static str, &'static str) {
    let e = err.to_lowercase();
    if e.contains("dns") || e.contains("lookup") || e.contains("resolve") || e.contains("name or service") {
        ("webfetch_dns_failure", "the host name did not resolve: check the domain for a typo, or that the site still exists")
    } else if e.contains("timed out") || e.contains("timeout") {
        ("webfetch_timeout", "the request timed out: the site may be slow or blocking us, so retry once or use another source")
    } else if e.contains("certificate") || e.contains("tls") || e.contains("ssl") {
        ("webfetch_tls_failure", "the TLS certificate was not accepted: this is a site problem, not a URL problem, so use another source")
    } else if e.contains("refused") || e.contains("connection reset") || e.contains("unreachable") {
        ("webfetch_connection_failed", "the connection was refused or dropped: the site may be down or blocking us, so try another source")
    } else {
        ("webfetch_fetch_failed", "the request failed before a response arrived: retrying once is reasonable, then use another source")
    }
}

/// DELIBERATE DEVIATION from the reference, recorded here because there is no deviations list in
/// this tree yet: the reference's WebFetch requires `prompt` (contracts/src/tools/webfetch.ts:14-17)
/// because its result is an ANSWER produced by a small fast model against the page
/// (handlers/webfetch.ts:40-47). Ours returns the page text and has no model call in this path, so a
/// required prompt would be a promise we cannot keep: the model would send a question and get text
/// back. `prompt` is therefore optional, and the description says plainly that it is not answered
/// here. Making it required becomes right on the day the answer semantics are built, not before.
pub struct WebFetch {
    pub http: Arc<dyn HttpClient>,
    pub allow_private: bool,
}

impl Tool for WebFetch {
    fn name(&self) -> &str {
        "WebFetch"
    }
    fn description(&self) -> String {
        "Fetches a URL and returns the page as readable text (HTML is converted to markdown-like text). This tool's cap is 100,000 characters; past it the reply says how many characters were dropped and how to continue, and a very large result may be trimmed again before it reaches you. Link text is kept; if the page has 40 or fewer distinct destinations the first 20 are listed at the end, otherwise the count is stated and no list is given. An http:// URL is upgraded to https:// before the fetch; if that fails the failure says so and the URL is not retried in the clear. `prompt` is optional and is NOT answered here - this tool returns the page, and the prompt is passed through as a note for you to apply yourself. Private and loopback addresses are blocked. Pages that need a login (Google Docs, Jira, Confluence, private GitHub) fail: use the site's own tool, gh, or an authenticated MCP tool instead. A redirect to a different host is returned to you rather than followed: call again with the redirect URL. The fetch is bounded at 60 seconds. Failures say what to do next.".into()
    }
    fn input_schema(&self) -> Value {
        let mut schema = json!({"type":"object","properties":{
            "url":{"type":"string","format":"uri","description":"The URL to fetch content from"},
            "prompt":{"type":"string"}
        },"required":["url"],"additionalProperties":false});
        crate::contract::fill_property_descriptions(&mut schema, "WebFetch");
        schema
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Network
    }
    fn permission_target(&self, input: &Value) -> Option<String> {
        input.get("url").and_then(Value::as_str).map(str::to_string)
    }
    fn call(&self, _ctx: &ToolCtx, input: Value) -> ToolResult {
        let started = std::time::Instant::now();
        let requested = str_arg(&input, "url")?.trim().to_string();
        let cleaned = without_tracking(&requested);
        if !(cleaned.starts_with("http://") || cleaned.starts_with("https://")) {
            return Err(ToolError::InvalidInput(
                "[webfetch_unsupported_protocol] only http(s) URLs are supported: give a full https:// URL".into(),
            ));
        }
        // http is upgraded before the request: a page fetched in the clear can be rewritten in
        // transit and the model reading it cannot tell. If the upgraded request fails, the failure
        // says so; nothing is retried in the clear behind the caller's back.
        let upgraded_from: Option<String> = cleaned.strip_prefix("http://").map(|_| cleaned.clone());
        let upgraded = match &upgraded_from {
            Some(_) => format!("https://{}", &cleaned["http://".len()..]),
            None => cleaned.clone(),
        };
        let url = upgraded.as_str();
        let upgrade_note = |asked: &str| match &upgraded_from {
            Some(orig) => format!(
                "\n[this URL was upgraded from {orig} to {asked} before the request, and it was not retried in the clear]"
            ),
            None => String::new(),
        };
        let host = host_of(url);
        if !self.allow_private && is_private_host(&host) {
            return Err(ToolError::PermissionDenied(format!(
                "[webfetch_private_address] fetching private or local address `{host}` is blocked: use a public URL, or curl via Bash for a local server"
            )));
        }
        let resp = self
            .http
            .get_with_timeout(url, MAX_FETCH_BYTES, FETCH_TIMEOUT_MS)
            .map_err(|e| {
                // A guard refusal carries its own code and its own move, and it is not a transport
                // failure: classifying it as one would append "retrying once is reasonable" to the
                // one failure a retry can never pass.
                if e.starts_with("[webfetch_") {
                    ToolError::Io(format!("{e}{}", upgrade_note(url)))
                } else {
                    let (code, advice) = transport_failure(&e);
                    ToolError::Io(format!("[{code}] fetch failed: {e} - {advice}{}", upgrade_note(url)))
                }
            })?;
        let fhost = host_of(&resp.final_url);
        if fhost != host && !fhost.is_empty() {
            let strip = |h: &str| h.trim_start_matches("www.").to_string();
            if strip(&fhost) != strip(&host) {
                return Ok(ToolOutput::ok(format!("REDIRECT DETECTED: the URL redirected to a different host.\nOriginal: {url}\nRedirect: {}\nCall WebFetch again with the redirect URL to fetch its content.", resp.final_url))
                    .with_meta(json!({"reason":"cross_host_redirect","redirect":resp.final_url,"redirects":[{"from":url,"to":resp.final_url,"status":resp.status}],"status":resp.status})));
            }
            if !self.allow_private && is_private_host(&fhost) {
                return Err(ToolError::PermissionDenied(format!(
                    "[webfetch_private_address] the URL redirected to private address `{fhost}`, which is blocked: use the public URL instead"
                )));
            }
        }
        if resp.status >= 400 {
            let (code, advice) = status_failure(resp.status);
            return Ok(ToolOutput::err(format!(
                "[{code}] HTTP {} fetching {url}: {advice}{}",
                resp.status,
                upgrade_note(url)
            ))
            .with_meta(json!({"reason":"http_error","code":code,"url":resp.final_url,"status":resp.status})));
        }
        let ct = resp.content_type.to_lowercase();
        if !(ct.is_empty() || ct.starts_with("text/") || ct.contains("json") || ct.contains("xml") || ct.contains("javascript")) {
            // "unsupported content type" is a wall with no door. Each class says what to use instead.
            let advice = if ct.contains("pdf") {
                "this is a PDF, and WebFetch returns readable text - it does not convert PDFs. Download it with Bash (`curl -L -o page.pdf <url>`) and open it with the Read tool"
            } else if ct.starts_with("image/") {
                "this is an image, and WebFetch returns text. Download it and view it with the Read tool"
            } else if ct.starts_with("audio/") || ct.starts_with("video/") {
                "this is audio or video, and WebFetch returns text. Download it and use the media tooling"
            } else {
                "WebFetch returns readable text only. Download the file with Bash and open it with the Read tool"
            };
            return Err(ToolError::InvalidInput(format!("[webfetch_unsupported_content_type] {}: {advice}", resp.content_type)));
        }
        let raw = String::from_utf8_lossy(&resp.body).into_owned();
        let mut text = if ct.contains("html") || (ct.is_empty() && raw.trim_start().starts_with('<')) { html_to_text(&raw) } else { raw };
        if text.trim().is_empty() {
            // A page that reduces to nothing is not a success with empty content: the model cannot
            // tell that apart from a page that really is blank, and it will retry the same thing.
            return Ok(ToolOutput::err(format!(
                "[webfetch_empty_page] WebFetch got HTTP {} from {url} ({} bytes of {}) but no readable text after removing markup and scripts: the page is empty, or its content is not in the HTML. Fetching the same URL again will not change that; the content may need a browser, so try another source",
                resp.status,
                resp.body.len(),
                if resp.content_type.is_empty() { "an unknown content type" } else { &resp.content_type }
            ))
            .with_meta(json!({"reason":"empty_page","code":"webfetch_empty_page","url":resp.final_url,"status":resp.status,"bytes":resp.body.len(),"empty":true})));
        }
        let total_chars = text.chars().count();
        let truncated = total_chars > MAX_FETCH_CHARS;
        if truncated {
            text = text.chars().take(MAX_FETCH_CHARS).collect::<String>()
                + &format!(
                    "\n[content truncated: the first {MAX_FETCH_CHARS} of {total_chars} characters are what this tool returns, and a very large result may be trimmed again before it reaches you; the remaining {} characters were not returned. Fetch a narrower URL (a section or an anchor) or ask for a specific part to get the rest.]",
                    total_chars - MAX_FETCH_CHARS
                );
        }
        let prompt = input.get("prompt").and_then(Value::as_str).unwrap_or("");
        let head = if prompt.is_empty() { String::new() } else { format!("[Requested: {prompt}]\n\n") };
        // A same-host redirect used to be invisible: the model saw content from a URL it did not ask
        // for and could not tell. One line, only when it moved.
        let moved = if resp.final_url != url && !resp.final_url.is_empty() {
            format!("[final URL after redirects: {}]\n\n", resp.final_url)
        } else {
            String::new()
        };
        // Both units, because the cap is on characters and the contract declares bytes: a reader
        // must never have to infer one from the other.
        let body = format!("{head}{moved}{text}");
        let chars_returned = body.chars().count();
        let bytes_returned = body.len();
        // The contract's shape, taken from the reference's WebFetchOutput (webfetch.ts:85-98): url,
        // finalUrl, status, statusText, contentType, bytes, durationMs, result, cacheHit, redirects,
        // truncated. This meta used to emit different names for the same things and omit five
        // required fields entirely, so every successful fetch failed its own declared schema.
        //
        // Two names are gone rather than kept: `requested` was `url` under a second name, and
        // `charsReturned` was the length of `result` under a second name. Nothing else was removed.
        // `reason`, `upgradedFrom`, `timeoutMs`, `chars` and `bytesReturned` stay because they carry
        // something the contract's fields cannot express, and the schema now declares them.
        Ok(ToolOutput::ok(body).with_meta(json!({
            "url": requested,
            "finalUrl": resp.final_url,
            "status": resp.status,
            "statusText": status_text(resp.status),
            "contentType": resp.content_type,
            "bytes": resp.body.len(),
            "durationMs": started.elapsed().as_millis() as u64,
            "result": text,
            "cacheHit": false,
            "redirects": if resp.final_url != url && !resp.final_url.is_empty() { json!([{"from":url,"to":resp.final_url,"status":resp.status}]) } else { json!([]) },
            "truncated": truncated,
            "reason": if truncated { "truncated" } else { "ok" },
            "upgradedFrom": upgraded_from,
            "timeoutMs": FETCH_TIMEOUT_MS,
            "chars": total_chars,
            "bytesReturned": bytes_returned
        })))
    }
}

/// The reason phrase for a status code. The reference calls `httpStatusText`; a fetch result has to
/// carry one because the contract requires `statusText`, and a client that shows "200" alone loses
/// the word the server sent.
fn status_text(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        304 => "Not Modified",
        307 => "Temporary Redirect",
        308 => "Permanent Redirect",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        408 => "Request Timeout",
        410 => "Gone",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "",
    }
}

const TRACKING: [&str; 10] = ["utm_", "fbclid", "gclid", "mc_", "ref", "ref_src", "igshid", "yclid", "_hsenc", "spm"];

/// Canonical key for result dedupe: scheme/www/fragment/tracking params/trailing slash removed.
pub fn url_key(url: &str) -> String {
    let u = url.split('#').next().unwrap_or(url);
    let rest = u.split("://").nth(1).unwrap_or(u);
    let (path, query) = match rest.split_once('?') {
        Some((p, q)) => (p, q),
        None => (rest, ""),
    };
    let path = path.trim_end_matches('/');
    let path = path.strip_prefix("www.").unwrap_or(path).to_lowercase();
    let mut q: Vec<&str> = query.split('&').filter(|kv| !kv.is_empty() && !TRACKING.iter().any(|t| kv.to_lowercase().starts_with(t))).collect();
    q.sort_unstable();
    if q.is_empty() {
        path
    } else {
        format!("{path}?{}", q.join("&"))
    }
}

fn tidy(s: &str, max: usize) -> String {
    let flat = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        return flat;
    }
    let cut: String = flat.chars().take(max).collect();
    let cut = match cut.rfind(' ') {
        Some(i) if i > max / 2 => cut[..i].to_string(),
        _ => cut,
    };
    format!("{}...", cut.trim_end_matches([',', ';', ':', '.', ' ']))
}

/// Dedupe by canonical URL (keeping the richer snippet), cap 3 results per domain, trim titles/snippets, and
/// rerank by fusing the provider's order with lexical relevance of title+snippet to the query (Arabic aware).
pub fn clean_hits(hits: Vec<SearchHit>, query: &str, max: usize) -> Vec<SearchHit> {
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut uniq: Vec<SearchHit> = vec![];
    for h in hits {
        if h.url.trim().is_empty() {
            continue;
        }
        let key = url_key(&h.url);
        match seen.get(&key) {
            Some(i) => {
                if h.snippet.len() > uniq[*i].snippet.len() {
                    uniq[*i].snippet = h.snippet;
                }
            }
            None => {
                seen.insert(key, uniq.len());
                uniq.push(h);
            }
        }
    }
    let q: std::collections::HashSet<String> = crate::semantic::tokenize(query).into_iter().collect();
    let mut rel: Vec<(usize, f32)> = uniq
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let t: std::collections::HashSet<String> = crate::semantic::tokenize(&h.title).into_iter().collect();
            let s: std::collections::HashSet<String> = crate::semantic::tokenize(&h.snippet).into_iter().collect();
            let score = q.iter().map(|w| (t.contains(w) as u8 as f32) * 2.0 + s.contains(w) as u8 as f32).sum::<f32>();
            (i, score)
        })
        .collect();
    rel.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut rrf = vec![0f32; uniq.len()];
    for (rank, (i, _)) in rel.iter().enumerate() {
        rrf[*i] += 0.8 / (60.0 + rank as f32);
    }
    for (i, r) in rrf.iter_mut().enumerate() {
        *r += 1.0 / (60.0 + i as f32);
    }
    let mut order: Vec<usize> = (0..uniq.len()).collect();
    order.sort_by(|a, b| rrf[*b].total_cmp(&rrf[*a]).then(a.cmp(b)));
    let mut per_domain: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut out = vec![];
    for i in order {
        let h = &uniq[i];
        let d = host_of(&h.url);
        let n = per_domain.entry(d).or_insert(0);
        if *n >= 3 {
            continue;
        }
        *n += 1;
        out.push(SearchHit { title: tidy(&h.title, 120), url: h.url.clone(), snippet: tidy(&h.snippet, 280) });
        if out.len() >= max {
            break;
        }
    }
    out
}

/// The contract says WebSearch results come "from a US-only index". The index is whatever search
/// backend this build is configured with, so that clause is a claim about the host's code that
/// nothing in this crate can keep true - a model reading it would repeat a region as though it were
/// a property of the user's build. Same reasoning as the DbSchema scope note (db_tools.rs:688-690):
/// say what this build can keep true, and let the configuration be the answer.
pub const WEBSEARCH_CONTRACT_CLAUSE: &str = "from a US-only index";
pub const WEBSEARCH_LOCAL_CLAUSE: &str = "from the search backend this build is configured with";

pub struct WebSearch {
    pub provider: Arc<dyn SearchProvider>,
}

impl Tool for WebSearch {
    fn name(&self) -> &str {
        "WebSearch"
    }
    fn description(&self) -> String {
        // The contract's text, with one clause replaced - named as constants so the contract test can
        // assert that this is the ONLY deviation and that it is exactly this clause.
        crate::contract::get("WebSearch").unwrap().provider_description().replace(WEBSEARCH_CONTRACT_CLAUSE, WEBSEARCH_LOCAL_CLAUSE)
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{
            "query":{"type":"string","minLength":2,"description":"The search query to use"},
            "allowed_domains":{"type":"array","items":{"type":"string"},"description":"Only include search results from these domains"},
            "blocked_domains":{"type":"array","items":{"type":"string"},"description":"Never include search results from these domains"}
        },"required":["query"],"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Network
    }
    fn permission_target(&self, input: &Value) -> Option<String> {
        input.get("query").and_then(Value::as_str).map(str::to_string)
    }
    fn call(&self, _ctx: &ToolCtx, input: Value) -> ToolResult {
        let q = str_arg(&input, "query")?;
        let list = |k: &str| -> Vec<String> {
            input.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_lowercase())).collect()).unwrap_or_default()
        };
        let (allow, block) = (list("allowed_domains"), list("blocked_domains"));
        let hits = self.provider.search(q, &allow, &block).map_err(|e| ToolError::Io(format!("search failed: {e}")))?;
        let dom_ok = |h: &str, d: &String| h == d || h.ends_with(&format!(".{d}"));
        let hits: Vec<SearchHit> = hits
            .into_iter()
            .filter(|s| {
                let h = host_of(&s.url);
                (allow.is_empty() || allow.iter().any(|d| dom_ok(&h, d))) && !block.iter().any(|d| dom_ok(&h, d))
            })
            .collect();
        let hits = clean_hits(hits, q, 10);
        if hits.is_empty() {
            return Ok(ToolOutput::ok("No results found."));
        }
        let text = hits.iter().enumerate().map(|(i, h)| format!("{}. {}\n   {}\n   {}", i + 1, h.title, h.url, h.snippet)).collect::<Vec<_>>().join("\n");
        Ok(ToolOutput::ok(text).with_meta(json!({"results":hits.iter().map(|h| json!({"title":h.title,"url":h.url,"snippet":h.snippet})).collect::<Vec<_>>()})))
    }
}

#[cfg(test)]
mod chain_tests {
    use super::*;

    struct Fail;
    impl SearchProvider for Fail {
        fn search(&self, _q: &str, _a: &[String], _b: &[String]) -> Result<Vec<SearchHit>, String> {
            Err("WebSearch needs an Anthropic-compatible provider".into())
        }
    }
    struct Fixed(&'static str);
    impl SearchProvider for Fixed {
        fn search(&self, _q: &str, _a: &[String], _b: &[String]) -> Result<Vec<SearchHit>, String> {
            Ok(vec![SearchHit { title: self.0.into(), url: "https://x.example/".into(), snippet: String::new() }])
        }
    }

    #[test]
    fn chain_falls_back_on_provider_error() {
        let c = ChainSearch { providers: vec![Arc::new(Fail), Arc::new(Fixed("fallback"))] };
        let hits = c.search("q", &[], &[]).unwrap();
        assert_eq!(hits[0].title, "fallback");
        // the primary is preferred when it works
        let c = ChainSearch { providers: vec![Arc::new(Fixed("native")), Arc::new(Fixed("fallback"))] };
        assert_eq!(c.search("q", &[], &[]).unwrap()[0].title, "native");
        // all providers failing returns the last error
        let c = ChainSearch { providers: vec![Arc::new(Fail)] };
        assert!(c.search("q", &[], &[]).unwrap_err().contains("Anthropic"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ctx_for_tests, Registry};
    use std::sync::Mutex;

    struct Fake(&'static str, &'static str, &'static str);
    impl HttpClient for Fake {
        fn get(&self, url: &str, _: usize) -> Result<HttpResponse, String> {
            Ok(HttpResponse { status: 200, final_url: if self.2.is_empty() { url.to_string() } else { self.2.to_string() }, content_type: self.1.into(), body: self.0.as_bytes().to_vec(), redirect_location: None })
        }
    }

    #[test]
    fn search_results_deduped_trimmed_and_reranked() {
        let h = |t: &str, u: &str, s: &str| SearchHit { title: t.into(), url: u.into(), snippet: s.into() };
        let long = "word ".repeat(100);
        let hits = vec![
            h("Unrelated page", "https://a.com/x", "nothing"),
            h("Rust async book", "https://www.rust-lang.org/async/?utm_source=x#top", "short"),
            h("Rust async book", "http://rust-lang.org/async", &long),
            h("اختبار البحث في Rust", "https://b.com/1", "x"),
            h("e1", "https://spam.com/1", ""),
            h("e2", "https://spam.com/2", ""),
            h("e3", "https://spam.com/3", ""),
            h("e4", "https://spam.com/4", ""),
        ];
        let out = clean_hits(hits, "rust async", 10);
        assert_eq!(out.iter().filter(|x| x.url.contains("rust-lang.org")).count(), 1, "{out:?}");
        assert_eq!(out[0].url, "https://www.rust-lang.org/async/?utm_source=x#top", "{out:?}");
        assert!(out.iter().find(|x| x.url.contains("rust-lang")).unwrap().snippet.chars().count() <= 283);
        assert_eq!(out.iter().filter(|x| x.url.contains("spam.com")).count(), 3);
        assert_eq!(url_key("https://www.X.com/a/?utm_x=1&b=2&a=1#f"), "x.com/a?a=1&b=2");
    }

    #[test]
    fn html_conversion() {
        let t = html_to_text("<html><head><title>x</title></head><body><script>var a=1;</script><h1>عنوان &amp; more</h1><p>Hello <a href=\"https://a.b/c?d=1&amp;e=2\">link</a></p><ul><li>one</li><li>two</li></ul><!-- c --><style>p{}</style></body></html>");
        // The link is its text plus a footer entry, not an inline URL. This assertion changed on
        // purpose: inlining the href was the behaviour that cost 91k chars on one article.
        assert_eq!(
            t,
            "# عنوان & more\n\nHello link\n\n- one\n- two\n\nLinks (1 of 1):\n- https://a.b/c?d=1&e=2"
        );
    }

    #[test]
    fn links_are_text_with_a_bounded_first_appearance_footer() {
        // 25 distinct destinations, plus a fragment variant and a case/trailing-slash variant of the
        // first one. Before this change each link was inlined as `[text](url)`, so the body carried
        // every URL and a link-heavy page blew the fetch cap.
        let mut html = String::from("<p>");
        for i in 1..=25 {
            html.push_str(&format!("<a href=\"https://ex.com/p{i}\">item {i}</a> "));
        }
        html.push_str("<a href=\"https://ex.com/p1#frag\">again</a> <a href=\"https://EX.com/p1/\">again</a></p>");
        let t = html_to_text(&html);
        assert!(!t.contains("](http"), "link urls must not be inlined:\n{t}");
        assert!(t.contains("item 1") && t.contains("item 25"), "link text stays:\n{t}");
        assert!(
            t.contains("Links (20 of 25):"),
            "the footer must be bounded and honest about the total:\n{}",
            &t[t.len().saturating_sub(300)..]
        );
        assert!(t.contains("\n- https://ex.com/p1\n"), "first appearance comes first:\n{t}");
        assert!(!t.contains("- https://ex.com/p21"), "past the cap is not listed:\n{t}");
        // A page with no links gets no footer at all.
        assert_eq!(html_to_text("<p>plain</p>"), "plain");
        // Past the list limit, the count is stated and nothing is listed: a page with hundreds of
        // links is chrome or citations, and twenty of them out of context are not worth the tokens.
        let mut many = String::from("<p>");
        for i in 1..=45 {
            many.push_str(&format!("<a href=\"https://ex.com/q{i}\">q{i}</a> "));
        }
        let t = html_to_text(&many);
        assert!(
            t.ends_with("Links: 45 distinct destinations, not listed."),
            "over the limit only the count is given:\n{}",
            &t[t.len().saturating_sub(200)..]
        );
        assert!(!t.contains("\n- https://ex.com/q"), "and no list:\n{t}");
    }

    #[test]
    fn a_page_with_no_readable_text_is_a_named_failure_not_an_empty_success() {
        // A 200 that carries no text: markup and scripts only. (A 403 already fails with its status
        // before we get here, which is why this case is the 200 one.)
        struct Empty200;
        impl HttpClient for Empty200 {
            fn get(&self, _: &str, _: usize) -> Result<HttpResponse, String> {
                Ok(HttpResponse {
                    final_url: "https://news.example/hub".into(),
                    status: 200,
                    content_type: "text/html".into(),
                    body: b"<html><head><title>Access Denied</title></head><body><script>block()</script></body></html>".to_vec(),
                    redirect_location: None,
                })
            }
        }
        let mut r = crate::Registry::with_builtin();
        r.register(Arc::new(WebFetch { http: Arc::new(Empty200), allow_private: false }));
        let ctx = crate::ctx_for_tests(std::path::Path::new("/tmp"));
        let o = r.execute(&ctx, "WebFetch", json!({"url":"https://news.example/hub"}));
        assert!(o.is_error, "an empty page is not a success: {}", o.text);
        assert!(o.text.contains("no readable text"), "{}", o.text);
        assert!(o.text.contains("HTTP 200"), "the status must be there so the model can decide: {}", o.text);
    }

    #[test]
    fn private_hosts_blocked() {
        for h in ["localhost", "127.0.0.1", "10.1.2.3", "192.168.0.1", "172.20.0.1", "169.254.169.254", "::1", "x.local", "2130706433", "::ffff:127.0.0.1"] {
            assert!(is_private_host(h), "{h}");
        }
        for h in ["example.com", "8.8.8.8", "172.32.0.1"] {
            assert!(!is_private_host(h), "{h}");
        }
        assert_eq!(host_of("http://user:pw@Example.com:8080/a"), "example.com");
        assert_eq!(host_of("http://[::1]:80/"), "::1");
    }

    #[test]
    fn fetch_flow() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let mk = |f: Fake| {
            let mut r = Registry::new();
            r.register(Arc::new(WebFetch { http: Arc::new(f), allow_private: false }));
            r
        };
        let r = mk(Fake("<p>hi</p>", "text/html", ""));
        let o = r.execute(&ctx, "WebFetch", json!({"url":"https://example.com/x","prompt":"greeting"}));
        assert!(o.text.contains("hi") && o.text.contains("[Requested: greeting]"), "{}", o.text);
        let o = r.execute(&ctx, "WebFetch", json!({"url":"http://127.0.0.1:8080/"}));
        assert!(o.is_error && o.text.contains("blocked"));
        let o = r.execute(&ctx, "WebFetch", json!({"url":"file:///etc/passwd"}));
        assert!(o.is_error);
        let r = mk(Fake("x", "text/html", "https://other.org/y"));
        let o = r.execute(&ctx, "WebFetch", json!({"url":"https://example.com/x"}));
        assert!(o.text.contains("REDIRECT DETECTED") && o.text.contains("other.org"));
        let r = mk(Fake("x", "text/html", "http://169.254.169.254/"));
        let o = r.execute(&ctx, "WebFetch", json!({"url":"https://example.com/x"}));
        assert!(o.text.contains("REDIRECT"), "redirect to other host is reported, not followed: {}", o.text);
        let r = mk(Fake("\u{0}", "image/png", ""));
        assert!(r.execute(&ctx, "WebFetch", json!({"url":"https://example.com/i"})).is_error);
    }

    #[test]
    fn search_filters() {
        struct P;
        impl SearchProvider for P {
            fn search(&self, _: &str, _: &[String], _: &[String]) -> Result<Vec<SearchHit>, String> {
                Ok(vec![
                    SearchHit { title: "A".into(), url: "https://docs.rs/x".into(), snippet: "s".into() },
                    SearchHit { title: "B".into(), url: "https://spam.com/y".into(), snippet: "s".into() },
                ])
            }
        }
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let mut r = Registry::new();
        r.register(Arc::new(WebSearch { provider: Arc::new(P) }));
        let o = r.execute(&ctx, "WebSearch", json!({"query":"rust","blocked_domains":["spam.com"]}));
        assert!(o.text.contains("docs.rs") && !o.text.contains("spam.com"), "{}", o.text);
    }

    struct Status(u16);
    impl HttpClient for Status {
        fn get(&self, url: &str, _: usize) -> Result<HttpResponse, String> {
            Ok(HttpResponse { status: self.0, final_url: url.to_string(), content_type: "text/html".into(), body: b"<p>x</p>".to_vec(), redirect_location: None })
        }
    }

    struct NetFail(&'static str);
    impl HttpClient for NetFail {
        fn get(&self, _: &str, _: usize) -> Result<HttpResponse, String> {
            Err(self.0.to_string())
        }
    }

    fn fetch_with(http: Arc<dyn HttpClient>, url: &str) -> ToolOutput {
        let mut r = Registry::new();
        r.register(Arc::new(WebFetch { http, allow_private: false }));
        let ctx = ctx_for_tests(std::path::Path::new("/tmp"));
        r.execute(&ctx, "WebFetch", json!({"url": url}))
    }

    #[test]
    fn a_404_says_the_page_does_not_exist_and_what_to_do_next() {
        let o = fetch_with(Arc::new(Status(404)), "https://example.com/gone");
        assert!(o.is_error, "{}", o.text);
        assert!(o.text.contains("HTTP 404"), "{}", o.text);
        assert!(o.text.contains("does not exist"), "the state must be named, not just the code: {}", o.text);
        assert!(o.text.contains("search"), "and the next step: {}", o.text);
    }

    #[test]
    fn a_429_says_to_wait_instead_of_retrying_now() {
        let o = fetch_with(Arc::new(Status(429)), "https://example.com/busy");
        assert!(o.is_error, "{}", o.text);
        assert!(o.text.contains("rate-limiting"), "{}", o.text);
        assert!(o.text.contains("wait"), "{}", o.text);
    }

    #[test]
    fn a_transport_failure_names_its_class_and_the_next_step() {
        let o = fetch_with(Arc::new(NetFail("dns error: failed to lookup address information")), "https://nope.invalid/x");
        assert!(o.is_error, "{}", o.text);
        assert!(o.text.contains("did not resolve"), "{}", o.text);
        let o = fetch_with(Arc::new(NetFail("operation timed out")), "https://slow.example/x");
        assert!(o.text.contains("timed out"), "{}", o.text);
    }

    #[test]
    fn truncation_says_how_much_came_back_and_how_to_get_the_rest() {
        let big: &'static str = Box::leak("a".repeat(MAX_FETCH_CHARS + 5_000).into_boxed_str());
        let o = fetch_with(Arc::new(Fake(big, "text/plain", "")), "https://example.com/big");
        assert!(!o.is_error, "{}", o.text);
        // The sizes and the way onward are still stated: WebFetch's own footer is in the stored
        // text, and the envelope states the sizes and points at the rest.
        let path = o.meta["artifactPath"].as_str().expect("artifactPath on the meta");
        let stored = std::fs::read_to_string(path).unwrap();
        assert!(stored.contains(&format!("the first {MAX_FETCH_CHARS} of {}", MAX_FETCH_CHARS + 5_000)), "the sizes must be stated: {}", &stored[stored.len().saturating_sub(300)..]);
        assert!(stored.contains("were not returned"), "{}", &stored[stored.len().saturating_sub(300)..]);
        assert!(stored.contains("narrower URL"), "and how to continue: {}", &stored[stored.len().saturating_sub(300)..]);
        assert!(o.text.contains(&format!("of {} bytes", stored.chars().count())), "the envelope states the size too: {}", &o.text[o.text.len().saturating_sub(300)..]);
    }

    #[test]
    fn a_same_host_redirect_states_the_final_url() {
        let o = fetch_with(Arc::new(Fake("<p>hi</p>", "text/html", "https://example.com/other")), "https://example.com/x");
        assert!(!o.is_error, "{}", o.text);
        assert!(o.text.contains("[final URL after redirects: https://example.com/other]"), "{}", o.text);
    }

    struct Recorder(Arc<Mutex<Vec<String>>>);
    impl HttpClient for Recorder {
        fn get(&self, url: &str, _: usize) -> Result<HttpResponse, String> {
            self.0.lock().unwrap().push(url.to_string());
            Ok(HttpResponse { status: 200, final_url: url.to_string(), content_type: "text/html".into(), body: b"<p>ok</p>".to_vec(), redirect_location: None })
        }
    }

    struct Typed(&'static str);
    impl HttpClient for Typed {
        fn get(&self, url: &str, _: usize) -> Result<HttpResponse, String> {
            Ok(HttpResponse { status: 200, final_url: url.to_string(), content_type: self.0.into(), body: b"%PDF-1.7".to_vec(), redirect_location: None })
        }
    }

    #[test]
    fn tracking_parameters_are_stripped_before_the_fetch() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let o = fetch_with(Arc::new(Recorder(seen.clone())), "https://example.com/p?utm_source=x&id=2&fbclid=z#top");
        assert!(!o.is_error, "{}", o.text);
        let got = seen.lock().unwrap().clone();
        assert_eq!(got, vec!["https://example.com/p?id=2#top".to_string()], "tracking params go, everything else stays");
        assert_eq!(o.meta["url"], json!("https://example.com/p?utm_source=x&id=2&fbclid=z#top"), "the URL the model asked for is `url`, the contract's name for it");
    }

    #[test]
    fn a_pdf_says_what_to_do_instead_of_just_refusing() {
        let o = fetch_with(Arc::new(Typed("application/pdf")), "https://example.com/doc.pdf");
        assert!(o.is_error, "{}", o.text);
        assert!(o.text.contains("PDF"), "{}", o.text);
        assert!(o.text.contains("Read tool"), "the way out must be named: {}", o.text);
    }

    #[test]
    fn a_link_heavy_page_comes_back_complete_and_untruncated() {
        // The harm this pins: a page whose links dominated the budget lost 46% of itself to a
        // footer that listed them. 913 destinations, and the page must arrive whole.
        let mut html = String::from("<html><body>");
        for i in 0..913 {
            html.push_str(&format!("<p>paragraph {i} with <a href=\"https://ex.com/{i}\">link {i}</a></p>"));
        }
        html.push_str("</body></html>");
        let body: &'static str = Box::leak(html.into_boxed_str());
        let o = fetch_with(Arc::new(Fake(body, "text/html", "")), "https://example.com/many");
        assert!(!o.is_error, "{}", o.text);
        // The page still arrives whole: it is stored whole, and the preview points at it. The claim
        // this test pins - 913 links counted, not listed, and no footer eating the body - is
        // asserted on the stored text.
        let path = o.meta["artifactPath"].as_str().expect("artifactPath on the meta");
        let stored = std::fs::read_to_string(path).unwrap();
        assert!(!stored.contains("[content truncated"), "the page must arrive whole");
        assert!(stored.chars().count() <= MAX_FETCH_CHARS, "{}", stored.chars().count());
        assert!(stored.contains("Links: 913 distinct destinations, not listed."), "the count is stated instead of a list: {}", &stored[stored.len().saturating_sub(200)..]);
        assert!(o.text.contains("Read the rest with Read"), "{}", &o.text[o.text.len().saturating_sub(200)..]);
    }

    /// The page that broke this tool in the field had 913 distinct destinations, and half of it
    /// never reached the model. The boundary tests we had held at 25 and 45 links; none of them
    /// asserted the thing that actually happened, which was a real page losing part of itself. This
    /// is that page: 913 destinations and a final paragraph that must survive, whatever the footer
    /// decides to do with the list.
    #[test]
    fn a_page_with_913_destinations_comes_back_whole() {
        let mut html = String::from("<html><body>");
        for i in 0..913 {
            html.push_str(&format!("<p><a href=\"https://example.com/item/{i}\">item {i}</a> the body text of entry {i}</p>"));
        }
        html.push_str("<p>FINAL-PARAGRAPH: this is the last thing on the page.</p></body></html>");
        let body: &'static str = Box::leak(html.into_boxed_str());
        let o = fetch_with(Arc::new(Fake(body, "text/html", "")), "https://example.com/many");
        assert!(!o.is_error, "{}", o.text);
        // The page still comes back whole: whole in the store, and the envelope points there. The
        // claims are asserted on the stored text, which is what the model reads when it follows the
        // line.
        let path = o.meta["artifactPath"].as_str().expect("artifactPath on the meta");
        let stored = std::fs::read_to_string(path).unwrap();
        assert!(stored.contains("FINAL-PARAGRAPH"), "the end of the page must survive: {}", &stored[stored.len().saturating_sub(200)..]);
        assert!(stored.contains("the body text of entry 912"), "the last entry's text must survive");
        assert!(stored.contains("Links: 913 distinct destinations, not listed."), "the count is stated instead of a list: {}", &stored[stored.len().saturating_sub(200)..]);
        assert!(stored.chars().count() < MAX_FETCH_CHARS, "the whole page fits under the cap: {}", stored.chars().count());
    }

    /// Every failure carries a stable `reason` code next to the prose, so a caller can branch
    /// without parsing English, and a success carries the fields a caller needs to know what it got:
    /// the content type, the size, whether it was truncated, the redirect chain and the deadline the
    /// fetch ran under.
    #[test]
    fn webfetch_metas_carry_a_reason_code_and_the_facts() {
        let page = "<html><body><p>hello</p></body></html>";
        let ok = fetch_with(Arc::new(Fake(page, "text/html", "")), "https://example.com/a");
        assert!(!ok.is_error, "{}", ok.text);
        assert_eq!(ok.meta["reason"], json!("ok"), "{}", ok.meta);
        assert_eq!(ok.meta["contentType"], json!("text/html"), "{}", ok.meta);
        assert_eq!(ok.meta["redirects"], json!([]), "a page that did not move has no redirects: {}", ok.meta);

        struct Missing;
        impl HttpClient for Missing {
            fn get(&self, _: &str, _: usize) -> Result<HttpResponse, String> {
                Ok(HttpResponse { status: 404, final_url: "https://example.com/gone".into(), content_type: "text/html".into(), body: b"nope".to_vec(), redirect_location: None })
            }
        }
        let bad = fetch_with(Arc::new(Missing), "https://example.com/gone");
        assert!(bad.is_error, "{}", bad.text);
        assert_eq!(bad.meta["reason"], json!("http_error"), "{}", bad.meta);
        assert_eq!(bad.meta["status"], json!(404), "{}", bad.meta);
    }

    /// An http:// page is fetched in the clear: anything on the path can rewrite it, and the model
    /// reading the result cannot tell. The reference upgrades before the request (apps/zcode-cli/packages/core/src/tool/handlers/webfetch-url.ts:39-40)
    /// and so does this now, and a failed upgrade says what happened instead of quietly retrying.
    #[test]
    fn http_is_upgraded_before_the_request() {
        struct Seen(Mutex<Vec<String>>);
        impl HttpClient for Seen {
            fn get(&self, url: &str, _: usize) -> Result<HttpResponse, String> {
                self.0.lock().unwrap().push(url.to_string());
                Ok(HttpResponse { status: 200, final_url: url.into(), content_type: "text/plain".into(), body: b"page".to_vec(), redirect_location: None })
            }
        }
        let seen = Arc::new(Seen(Mutex::new(Vec::new())));
        let tool = WebFetch { http: seen.clone(), allow_private: false };
        let o = crate::Tool::call(&tool, &ctx_for_tests(std::path::Path::new("/tmp")), json!({"url": "http://example.com/a?utm_source=x"})).expect("the fetch succeeds");
        assert_eq!(*seen.0.lock().unwrap(), vec!["https://example.com/a".to_string()], "the request went out over https, tracking stripped");
        assert_eq!(o.meta["upgradedFrom"], json!("http://example.com/a"), "the result names the http URL that was upgraded, tracking already stripped: {}", o.meta);
        assert_eq!(o.meta["url"], json!("http://example.com/a?utm_source=x"), "{}", o.meta);
        assert!(!o.is_error, "{}", o.text);
    }

    /// A failed upgrade must not be retried in the clear, and the failure has to say the URL was
    /// upgraded, otherwise the model sees "connection refused" for a URL it never asked for.
    #[test]
    fn a_failed_upgrade_says_so_and_does_not_retry_in_the_clear() {
        struct Down;
        impl HttpClient for Down {
            fn get(&self, _: &str, _: usize) -> Result<HttpResponse, String> {
                Err("connection refused".into())
            }
        }
        let tool = WebFetch { http: Arc::new(Down), allow_private: false };
        let e = crate::Tool::call(&tool, &ctx_for_tests(std::path::Path::new("/tmp")), json!({"url": "http://example.com/a"})).expect_err("the fetch fails");
        let text = format!("{e}");
        assert!(text.contains("https://example.com/a"), "the failure names the URL actually tried: {text}");
        assert!(text.contains("upgraded from http://example.com/a"), "and says it was upgraded: {text}");
        assert!(text.contains("not retried in the clear"), "and that nothing was retried in the clear: {text}");

        struct Five;
        impl HttpClient for Five {
            fn get(&self, url: &str, _: usize) -> Result<HttpResponse, String> {
                Ok(HttpResponse { status: 500, final_url: url.into(), content_type: "text/html".into(), body: vec![], redirect_location: None })
            }
        }
        let tool = WebFetch { http: Arc::new(Five), allow_private: false };
        let o = crate::Tool::call(&tool, &ctx_for_tests(std::path::Path::new("/tmp")), json!({"url": "http://example.com/b"})).expect("the call returns a result");
        assert!(o.is_error, "{}", o.text);
        assert!(o.text.contains("upgraded from http://example.com/b"), "the status failure says it too: {}", o.text);
    }

    /// `timeoutMs` in the meta used to be checked against the constant that produced it, which is
    /// a constant equal to itself: it stayed green while the client the app builds ignored the
    /// deadline and enforced its own 30 seconds. The bound is now checked where it is handed over.
    #[test]
    fn the_client_receives_the_deadline_the_contract_states() {
        struct Recorder(Mutex<Vec<u64>>);
        impl HttpClient for Recorder {
            fn get(&self, url: &str, _: usize) -> Result<HttpResponse, String> {
                Ok(HttpResponse { status: 200, final_url: url.into(), content_type: "text/plain".into(), body: b"x".to_vec(), redirect_location: None })
            }
            fn get_with_timeout(&self, url: &str, max: usize, timeout_ms: u64) -> Result<HttpResponse, String> {
                self.0.lock().unwrap().push(timeout_ms);
                self.get(url, max)
            }
        }
        let rec = Arc::new(Recorder(Mutex::new(Vec::new())));
        let tool = WebFetch { http: rec.clone(), allow_private: false };
        let o = crate::Tool::call(&tool, &ctx_for_tests(std::path::Path::new("/tmp")), json!({"url": "https://example.com/a"})).expect("the fetch succeeds");
        assert_eq!(*rec.0.lock().unwrap(), vec![FETCH_TIMEOUT_MS], "the deadline the client is handed is the one the contract states");
        assert_eq!(o.meta["timeoutMs"], json!(FETCH_TIMEOUT_MS), "and the result reports the same number: {}", o.meta);
    }

    /// The contract's description used to be the reference's, word for word: it promised the answer
    /// to `prompt` from a small fast model and a 15-minute page cache, and this tool does neither.
    /// A description is the contract in practice, so this asserts ours describes what ours does.
    #[test]
    fn the_contract_description_describes_this_tool() {
        let c = crate::contract::all().iter().find(|c| c.name == "WebFetch").expect("WebFetch is in the catalog");
        let d = c.meta["description"].as_str().expect("a description");
        assert!(d.contains("100,000 characters"), "the cap is stated: {d}");
        assert!(d.contains("NOT answered here"), "the prompt's role is stated: {d}");
        assert!(d.contains("need a login"), "a model is told before it calls that authenticated pages fail, and what to use instead: {d}");
        assert!(!d.contains("small fast model"), "we do not run a model here: {d}");
        assert!(!d.contains("cached for 15 minutes"), "we do not cache: {d}");
    }

    /// The declared ceiling used to be 100,000 BYTES while the cap it describes is 100,000
    /// CHARACTERS. Arabic is two bytes per character, so this tool could return twice what the
    /// contract promised, and a reader that sized by the declaration would cut the page in half.
    /// The ceiling is now the worst case for a two-byte script, and this holds it to the code.
    #[test]
    fn the_declared_ceiling_covers_the_worst_case() {
        let c = crate::contract::all().iter().find(|c| c.name == "WebFetch").expect("WebFetch is in the catalog");
        let declared = c.meta["maxOutputBytes"].as_u64().expect("a byte ceiling") as usize;
        assert_eq!(declared, DECLARED_MAX_OUTPUT_BYTES, "the contract and the code state one number");
        assert!(declared >= 2 * MAX_FETCH_CHARS, "a two-byte script fills {declared} bytes at the cap");
    }

    /// Arabic is what this user writes all day, at two bytes per character. A page of exactly
    /// 100,000 characters must come back whole, unbroken, and fit the ceiling the contract declares;
    /// without this the raise is a number with no proof behind it. Measured at the tool boundary:
    /// the executor's own context trim runs after this and is a separate bound.
    #[test]
    fn a_hundred_thousand_arabic_characters_come_back_whole() {
        let page: &'static str = Box::leak("\u{0645}".repeat(MAX_FETCH_CHARS).into_boxed_str());
        let tool = WebFetch { http: Arc::new(Fake(page, "text/plain", "")), allow_private: false };
        let o = crate::Tool::call(&tool, &ctx_for_tests(std::path::Path::new("/tmp")), json!({"url": "https://example.com/ar"})).expect("the fetch succeeds");
        assert!(!o.is_error, "{}", o.text);
        assert!(!o.text.contains("[content truncated"), "a page at the cap is not truncated");
        assert!(!o.text.contains('\u{FFFD}'), "no character was split at a boundary");
        assert_eq!(o.text.chars().count(), MAX_FETCH_CHARS, "every character came back");
        assert_eq!(o.text.len(), 2 * MAX_FETCH_CHARS, "two bytes each");
        assert_eq!(o.meta["reason"], json!("ok"), "{}", o.meta);
        assert_eq!(o.meta["result"].as_str().unwrap().chars().count(), MAX_FETCH_CHARS, "`result` is the text, so its length is the character count - `charsReturned` was that length under a second name and is gone: {}", o.meta);
        assert_eq!(o.meta["bytesReturned"], json!(2 * MAX_FETCH_CHARS), "the byte count is stated beside it: {}", o.meta);
        let c = crate::contract::all().iter().find(|c| c.name == "WebFetch").expect("WebFetch is in the catalog");
        let declared = c.meta["maxOutputBytes"].as_u64().expect("a byte ceiling");
        assert!(declared >= o.text.len() as u64, "the declared ceiling {declared} must cover the {} bytes returned", o.text.len());
    }

    /// The description and the truncation line both left the model to believe this tool's cap is
    /// what it receives. It is not: the executor trims every result again (8,000 tokens, about
    /// 26,400 characters), so "the first 100,000 ... are above" is false in the model's hands. Both
    /// now say whose cap it is and that a large result may be trimmed again.
    #[test]
    fn the_cap_is_this_tools_and_the_executor_may_return_less() {
        let big: &'static str = Box::leak("a".repeat(MAX_FETCH_CHARS + 5_000).into_boxed_str());
        let tool = WebFetch { http: Arc::new(Fake(big, "text/plain", "")), allow_private: false };
        let o = crate::Tool::call(&tool, &ctx_for_tests(std::path::Path::new("/tmp")), json!({"url": "https://example.com/big"})).expect("the fetch succeeds");
        let tail = &o.text[o.text.len().saturating_sub(400)..];
        assert!(tail.contains("what this tool returns"), "the truncation line scopes the cap to the tool: {tail}");
        assert!(tail.contains("trimmed again"), "it says the executor may return less: {tail}");
        assert!(tail.contains("were not returned"), "it still states what was dropped: {tail}");
        let c = crate::contract::all().iter().find(|c| c.name == "WebFetch").expect("WebFetch is in the catalog");
        let d = c.meta["description"].as_str().expect("a description");
        assert!(d.contains("This tool's cap"), "the description scopes the cap to the tool: {d}");
        assert!(d.contains("trimmed again"), "the description says the executor may return less: {d}");
        assert_eq!(d, WebFetch { http: Arc::new(Fake("", "text/plain", "")), allow_private: false }.description(), "the contract and the handler state one description");
    }

    /// A wall is not a wrong path. A 403 must lead with its own code and send the model somewhere
    /// else, because "check the URL and its parameters" points it at the thing that just failed.
    #[test]
    fn every_failure_carries_a_code_and_a_next_move() {
        struct Wall;
        impl HttpClient for Wall {
            fn get(&self, url: &str, _: usize) -> Result<HttpResponse, String> {
                Ok(HttpResponse { status: 403, final_url: url.into(), content_type: "text/html".into(), body: vec![], redirect_location: None })
            }
        }
        let o = fetch_with(Arc::new(Wall), "https://example.com/wall");
        assert!(o.is_error, "{}", o.text);
        assert!(o.text.starts_with("[webfetch_blocked]"), "the failure leads with its code: {}", o.text);
        assert!(!o.text.contains("check the path"), "a 403 is not a wrong path: {}", o.text);
        assert_eq!(o.meta["code"], json!("webfetch_blocked"), "the code is in the meta too: {}", o.meta);

        // Every status the tool can classify ends in a code and a move long enough to be an
        // instruction rather than a restatement of the status.
        for st in [400u16, 401, 403, 404, 410, 418, 429, 500, 503] {
            let (code, advice) = status_failure(st);
            assert!(code.starts_with("webfetch_"), "status {st} has a code: {code}");
            assert!(advice.len() > 40, "status {st} names a next move: {advice}");
        }
        assert_eq!(status_failure(401).0, "webfetch_needs_sign_in");
        assert!(status_failure(403).1.contains("another source"), "a wall is not a wrong path: {:?}", status_failure(403));
        assert_eq!(status_failure(404).0, "webfetch_not_found");
        assert_eq!(status_failure(429).0, "webfetch_rate_limited");
        assert_eq!(status_failure(503).0, "webfetch_server_error");

        for err in ["dns error: failed to lookup", "operation timed out", "invalid peer certificate", "connection refused", "something odd"] {
            let (code, advice) = transport_failure(err);
            assert!(code.starts_with("webfetch_"), "{err} has a code: {code}");
            assert!(advice.len() > 40, "{err} names a next move: {advice}");
        }
        assert_eq!(transport_failure("dns error: failed to lookup").0, "webfetch_dns_failure");
        assert_eq!(transport_failure("operation timed out").0, "webfetch_timeout");
        assert_eq!(transport_failure("invalid peer certificate").0, "webfetch_tls_failure");
    }

    /// The guard refuses a host before any request is made. That refusal is a policy answer with its
    /// own move, so it must survive WebFetch's transport classification instead of being re-filed as
    /// a fetch that failed and is worth retrying.
    #[test]
    fn a_guard_refusal_keeps_its_own_code() {
        struct Denied;
        impl HttpClient for Denied {
            fn get(&self, _: &str, _: usize) -> Result<HttpResponse, String> {
                Err("[webfetch_host_not_allowed] egress blocked: host 'x.example' is not on the allowlist (default-deny)".into())
            }
        }
        let o = fetch_with(Arc::new(Denied), "https://x.example/a");
        assert!(o.is_error, "{}", o.text);
        assert!(o.text.contains("[webfetch_host_not_allowed]"), "the guard's code survives: {}", o.text);
        assert!(!o.text.contains("[webfetch_fetch_failed]"), "it is not re-filed as a transport failure: {}", o.text);
        assert!(!o.text.contains("retrying once is reasonable"), "and it does not suggest the retry that would be denied again: {}", o.text);
    }

    /// WebSearch's description is the contract's, except for one clause. "From a US-only index" is a
    /// claim about whatever search backend this build is configured with - a property of the host's
    /// code that nothing in this crate can keep true, the same reasoning as the DbSchema scope note
    /// (db_tools.rs:688-690). The rest of the contract's sentence has to survive, so this test also
    /// catches the substitution silently doing nothing if the reference text changes.
    #[test]
    fn the_websearch_description_names_the_configured_backend_not_a_region() {
        struct P;
        impl SearchProvider for P {
            fn search(&self, _: &str, _: &[String], _: &[String]) -> Result<Vec<SearchHit>, String> {
                Ok(vec![])
            }
        }
        let d = crate::Tool::description(&WebSearch { provider: Arc::new(P) });
        assert!(d.contains("the search backend this build is configured with"), "the keepable claim: {d}");
        assert!(!d.contains("US-only"), "no region we cannot keep true: {d}");
        assert!(d.contains("return result blocks with titles, URLs and excerpts"), "the contract's sentence survives: {d}");
    }
}
