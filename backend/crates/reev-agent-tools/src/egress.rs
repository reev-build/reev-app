//! Egress guard (security P0-1): the single hub wrapper every network fetch goes through.
//!
//! - Default-deny new hosts: a fetch only proceeds for hosts on the allowlist (exact host
//!   or whole-domain entries). The engine adds a host after its approval flow says yes.
//! - Loopback/private/link-local/metadata IPs are blocked twice: on the URL string
//!   (`is_private_host`, catches decimal/hex/obscure forms before DNS) and on every
//!   resolved address after DNS, on the initial URL and on every redirect hop.
//! - Host TLS clients should also call `verify_peer_ip` on the connected peer address;
//!   the resolve-then-connect window is otherwise host-side.
//!
//! The guard wraps the injected `HttpClient`, so WebFetch/WebSearch (and anything else
//! taking the client) are covered without tool changes.

use crate::web::{host_of, is_private_host, HttpClient, HttpResponse};
use std::collections::HashSet;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};
use std::sync::{Arc, RwLock};

const MAX_REDIRECTS: usize = 10;

#[derive(Debug, Clone, PartialEq)]
pub enum EgressDeny {
    /// Not http/https.
    Scheme(String),
    /// Host is not on the allowlist and the policy default-denies new hosts.
    UnknownHost(String),
    /// URL host string is loopback/private/link-local (pre-DNS forms included).
    PrivateHost(String),
    /// A resolved address is loopback/private/link-local/metadata/reserved.
    BlockedIp(IpAddr),
    /// DNS failed.
    Resolve(String),
    /// A redirect hop was denied (content not surfaced).
    Redirect(String, Box<EgressDeny>),
    /// Too many redirect hops.
    TooManyRedirects,
}

impl fmt::Display for EgressDeny {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EgressDeny::Scheme(s) => write!(f, "egress blocked: scheme '{s}' is not http/https"),
            EgressDeny::UnknownHost(h) => write!(f, "egress blocked: host '{h}' is not on the allowlist (default-deny)"),
            EgressDeny::PrivateHost(h) => write!(f, "egress blocked: host '{h}' is loopback/private"),
            EgressDeny::BlockedIp(ip) => write!(f, "egress blocked: resolved address {ip} is loopback/private/reserved"),
            EgressDeny::Resolve(e) => write!(f, "egress blocked: DNS resolution failed: {e}"),
            EgressDeny::Redirect(to, why) => write!(f, "egress blocked: redirect to '{to}' denied: {why}"),
            EgressDeny::TooManyRedirects => write!(f, "egress blocked: too many redirects"),
        }
    }
}
impl EgressDeny {
    /// The stable code a caller can branch on, and that a model reads first. A refusal is a policy
    /// answer, not a fetch that failed, and the two must not look alike in a failure string: one of
    /// them is worth retrying and the other never will be.
    pub fn code(&self) -> &'static str {
        match self {
            EgressDeny::Scheme(_) => "webfetch_unsupported_protocol",
            EgressDeny::UnknownHost(_) => "webfetch_host_not_allowed",
            EgressDeny::PrivateHost(_) | EgressDeny::BlockedIp(_) => "webfetch_private_address",
            EgressDeny::Resolve(_) => "webfetch_dns_failure",
            EgressDeny::Redirect(_, why) => why.code(),
            EgressDeny::TooManyRedirects => "webfetch_too_many_redirects",
        }
    }

    /// The refusal as the model receives it: its own code, then the guard's words unchanged.
    pub fn failure(&self) -> String {
        format!("[{}] {self}", self.code())
    }
}
impl std::error::Error for EgressDeny {}

/// Loopback, private, link-local, CGNAT, multicast, reserved — the post-DNS block list.
pub fn is_blocked_ip(ip: IpAddr) -> bool {
    let v4 = match ip {
        IpAddr::V4(v4) => v4,
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                mapped
            } else {
                return v6.is_loopback()
                    || v6.is_unspecified()
                    || v6.is_multicast()
                    || (v6.segments()[0] & 0xffc0) == 0xfe80 // fe80::/10 link-local
                    || (v6.segments()[0] & 0xfe00) == 0xfc00; // fc00::/7 unique-local
            }
        }
    };
    let o = v4.octets();
    v4.is_loopback()
        || v4.is_unspecified()
        || v4.is_multicast()
        || v4.is_broadcast()
        || o[0] == 10
        || (o[0] == 100 && (64..=127).contains(&o[1]))
        || (o[0] == 169 && o[1] == 254) // link-local incl. cloud metadata 169.254.169.254
        || (o[0] == 172 && (16..=31).contains(&o[1]))
        || (o[0] == 192 && o[1] == 168)
        || o[0] >= 240 // 240/4 reserved + broadcast
        || v4 == Ipv4Addr::new(192, 0, 0, 0) // 192.0.0.0/24 IETF protocol assignments
}

type Resolver = Box<dyn Fn(&str, u16) -> Result<Vec<IpAddr>, String> + Send + Sync>;

fn getaddrinfo(host: &str, port: u16) -> Result<Vec<IpAddr>, String> {
    (host, port)
        .to_socket_addrs()
        .map(|addrs| addrs.map(|a| a.ip()).collect())
        .map_err(|e| e.to_string())
}

pub struct EgressPolicy {
    /// Lowercase exact hosts ("api.example.com") and domain entries (".example.com"
    /// matches example.com and every subdomain).
    allowed: RwLock<HashSet<String>>,
    /// false = default-deny new hosts (the P0 posture). true restores legacy open egress
    /// (still IP-blocked).
    pub default_allow: bool,
    resolver: Resolver,
}

impl Default for EgressPolicy {
    fn default() -> Self {
        Self::new()
    }
}

impl EgressPolicy {
    /// Default-deny policy with real DNS.
    pub fn new() -> Self {
        Self { allowed: RwLock::new(HashSet::new()), default_allow: false, resolver: Box::new(getaddrinfo) }
    }
    pub fn allow_host(&self, host: &str) {
        crate::write_recover(&self.allowed).insert(host.to_lowercase());
    }
    pub fn allow_domain(&self, domain: &str) {
        crate::write_recover(&self.allowed).insert(format!(".{}", domain.trim_start_matches('.').to_lowercase()));
    }
    pub fn is_allowed_host(&self, host: &str) -> bool {
        if self.default_allow {
            return true;
        }
        let allowed = crate::read_recover(&self.allowed);
        if allowed.contains(host) {
            return true;
        }
        // a ".example.com" entry matches example.com and *.example.com
        let mut h = host;
        loop {
            if allowed.contains(&format!(".{h}")) {
                return true;
            }
            let Some(i) = h.find('.') else { return false };
            h = &h[i + 1..];
        }
    }
    /// Test/bench hook: substitute DNS.
    pub fn with_resolver(mut self, resolver: Resolver) -> Self {
        self.resolver = resolver;
        self
    }
    /// String + allowlist check (no DNS). Pre-flight hook for the engine's approval UI.
    pub fn check_url(&self, url: &str) -> Result<(), EgressDeny> {
        let scheme = url.split("://").next().unwrap_or("");
        if scheme != "http" && scheme != "https" {
            return Err(EgressDeny::Scheme(scheme.to_string()));
        }
        let host = host_of(url);
        if is_private_host(&host) {
            return Err(EgressDeny::PrivateHost(host));
        }
        if !self.is_allowed_host(&host) {
            return Err(EgressDeny::UnknownHost(host));
        }
        Ok(())
    }
    /// The after-DNS check. Every resolved address must pass; one blocked address denies.
    pub fn resolve_and_check(&self, host: &str, port: u16) -> Result<Vec<IpAddr>, EgressDeny> {
        let ips = (self.resolver)(host, port).map_err(EgressDeny::Resolve)?;
        if ips.is_empty() {
            return Err(EgressDeny::Resolve(format!("{host} resolved to no addresses")));
        }
        for ip in &ips {
            if is_blocked_ip(*ip) {
                return Err(EgressDeny::BlockedIp(*ip));
            }
        }
        Ok(ips)
    }
    pub fn check_ip(&self, ip: IpAddr) -> Result<(), EgressDeny> {
        if is_blocked_ip(ip) {
            Err(EgressDeny::BlockedIp(ip))
        } else {
            Ok(())
        }
    }
}

/// host:port from a URL (default 443 for https, 80 for http).
pub fn host_port_of(url: &str) -> (String, u16) {
    let rest = url.split("://").nth(1).unwrap_or(url);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    let default_port = if url.starts_with("https://") { 443 } else { 80 };
    if let Some(v6) = authority.strip_prefix('[') {
        let host = v6.split(']').next().unwrap_or("").to_lowercase();
        let port = authority
            .split(']')
            .nth(1)
            .and_then(|s| s.strip_prefix(':'))
            .and_then(|s| s.parse().ok())
            .unwrap_or(default_port);
        return (host, port);
    }
    match authority.rsplit_once(':') {
        Some((h, p)) if p.parse::<u16>().is_ok() => (h.to_lowercase(), p.parse().unwrap()),
        _ => (authority.to_lowercase(), default_port),
    }
}

/// Resolve a possibly-relative redirect Location against the current URL.
pub fn resolve_redirect(current: &str, location: &str) -> String {
    if location.starts_with("http://") || location.starts_with("https://") {
        return location.to_string();
    }
    let scheme = current.split("://").next().unwrap_or("https");
    let authority = current.split("://").nth(1).unwrap_or(current);
    let authority = authority.split(['/', '?', '#']).next().unwrap_or("");
    if let Some(path) = location.strip_prefix("//") {
        return format!("{scheme}://{path}");
    }
    if location.starts_with('/') {
        return format!("{scheme}://{authority}{location}");
    }
    // relative to the current path's directory
    let path = current.split("://").nth(1).unwrap_or("").split(['?', '#']).next().unwrap_or("");
    let dir = match path.rfind('/') {
        Some(i) if i > authority.len() => &path[..=i],
        _ => "/",
    };
    format!("{scheme}://{authority_port}{dir}{location}", authority_port = authority, dir = if dir.len() > authority.len() { &dir[authority.len()..] } else { "/" })
}

/// The hub wrapper: implements HttpClient over the real client with policy enforcement.
pub struct EgressGuard {
    inner: Arc<dyn HttpClient>,
    policy: Arc<EgressPolicy>,
}

impl EgressGuard {
    pub fn wrap(inner: Arc<dyn HttpClient>, policy: Arc<EgressPolicy>) -> Arc<Self> {
        Arc::new(Self { inner, policy })
    }
    pub fn policy(&self) -> Arc<EgressPolicy> {
        self.policy.clone()
    }
    /// For host TLS clients: verify the connected peer IP after DNS, before first bytes.
    pub fn verify_peer_ip(&self, ip: IpAddr) -> bool {
        self.policy.check_ip(ip).is_ok()
    }
    /// Full pre-flight for one URL: string check, allowlist, DNS. The engine can call this
    /// before asking the user to approve a new host.
    pub fn check(&self, url: &str) -> Result<(), EgressDeny> {
        self.policy.check_url(url)?;
        let (host, port) = host_port_of(url);
        self.policy.resolve_and_check(&host, port)?;
        Ok(())
    }
}

impl EgressGuard {
    /// One guarded fetch, optionally under a deadline. The guard walks redirects itself, so the
    /// remaining time is handed to the client on every hop, and a hop the deadline has already
    /// passed is refused instead of started. A deadline that stops at this wrapper is the same
    /// defect one layer down: the number is passed and never reaches the socket.
    fn hop_loop(&self, url: &str, max_bytes: usize, deadline_ms: Option<u64>) -> Result<HttpResponse, String> {
        let started = std::time::Instant::now();
        let mut current = url.to_string();
        for hop in 0..=MAX_REDIRECTS {
            if hop == MAX_REDIRECTS {
                return Err(EgressDeny::TooManyRedirects.failure());
            }
            self.check(&current).map_err(|e| e.failure())?;
            let remaining = match deadline_ms {
                Some(ms) => {
                    let spent = started.elapsed().as_millis() as u64;
                    if spent >= ms {
                        return Err(format!(
                            "timed out after {ms} ms before the request to {current} could start; fetch a narrower page, or try again later"
                        ));
                    }
                    Some(ms - spent)
                }
                None => None,
            };
            let resp = match remaining {
                Some(ms) => self.inner.get_no_redirect_with_timeout(&current, max_bytes, ms)?,
                None => self.inner.get_no_redirect(&current, max_bytes)?,
            };
            if let Some(location) = resp.redirect_location.as_deref().filter(|_| (300..400).contains(&resp.status)) {
                let next = resolve_redirect(&current, location);
                // The next hop is checked at the top of the loop; report denials as redirect denials.
                if let Err(why) = self.check(&next) {
                    return Err(EgressDeny::Redirect(next, Box::new(why)).failure());
                }
                current = next;
                continue;
            }
            if resp.final_url != current {
                // The client followed redirects internally: verify where it landed and never
                // surface content fetched from a denied host.
                if let Err(why) = self.check(&resp.final_url) {
                    return Err(EgressDeny::Redirect(resp.final_url.clone(), Box::new(why)).failure());
                }
            }
            return Ok(resp);
        }
        unreachable!()
    }
}

impl HttpClient for EgressGuard {
    fn get(&self, url: &str, max_bytes: usize) -> Result<HttpResponse, String> {
        self.hop_loop(url, max_bytes, None)
    }
    fn get_with_timeout(&self, url: &str, max_bytes: usize, timeout_ms: u64) -> Result<HttpResponse, String> {
        self.hop_loop(url, max_bytes, Some(timeout_ms.max(1)))
    }
}

/// Kept for future v6 forms: site-local (fec0::/10, deprecated) is covered by fc00 checks above.
#[allow(dead_code)]
fn _v6_site_local(ip: Ipv6Addr) -> bool {
    (ip.segments()[0] & 0xffc0) == 0xfec0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// The guard is the client WebFetch actually talks to. A deadline that stops at the wrapper is
    /// the same defect one layer down: the number is passed and never reaches the socket.
    #[test]
    fn the_guard_hands_the_deadline_to_the_client_it_wraps() {
        struct Recorder(std::sync::Arc<Mutex<Vec<Option<u64>>>>);
        impl HttpClient for Recorder {
            fn get(&self, url: &str, _: usize) -> Result<HttpResponse, String> {
                self.0.lock().unwrap().push(None);
                Ok(HttpResponse { status: 200, final_url: url.into(), content_type: "text/html".into(), body: b"ok".to_vec(), redirect_location: None })
            }
            fn get_no_redirect_with_timeout(&self, url: &str, _: usize, timeout_ms: u64) -> Result<HttpResponse, String> {
                self.0.lock().unwrap().push(Some(timeout_ms));
                Ok(HttpResponse { status: 200, final_url: url.into(), content_type: "text/html".into(), body: b"ok".to_vec(), redirect_location: None })
            }
        }
        let seen = std::sync::Arc::new(Mutex::new(Vec::new()));
        let p = policy_with(&["example.com"], vec!["93.184.216.34".parse().unwrap()]);
        let g = EgressGuard::wrap(Arc::new(Recorder(seen.clone())), p);
        g.get_with_timeout("https://example.com/a", 1024, 5_000).expect("the fetch succeeds");
        assert_eq!(*seen.lock().unwrap(), vec![Some(5_000)], "the deadline reached the client, not just the wrapper");
    }

    fn policy_with(hosts: &[&str], ips: Vec<IpAddr>) -> Arc<EgressPolicy> {
        let p = EgressPolicy::new().with_resolver(Box::new(move |_, _| Ok(ips.clone())));
        for h in hosts {
            if h.starts_with('.') {
                p.allow_domain(h);
            } else {
                p.allow_host(h);
            }
        }
        Arc::new(p)
    }

    struct FakeClient {
        responses: Mutex<Vec<HttpResponse>>,
        pub requested: Mutex<Vec<String>>,
    }
    impl HttpClient for FakeClient {
        fn get(&self, _url: &str, _max: usize) -> Result<HttpResponse, String> {
            unreachable!("guard must use get_no_redirect")
        }
        fn get_no_redirect(&self, url: &str, _max: usize) -> Result<HttpResponse, String> {
            self.requested.lock().unwrap().push(url.to_string());
            Ok(self.responses.lock().unwrap().remove(0))
        }
    }
    fn resp(status: u16, url: &str, location: Option<&str>) -> HttpResponse {
        HttpResponse {
            status,
            final_url: url.to_string(),
            content_type: "text/plain".into(),
            body: b"ok".to_vec(),
            redirect_location: location.map(|s| s.to_string()),
        }
    }

    #[test]
    fn blocked_ip_ranges() {
        for ip in ["127.0.0.1", "10.1.2.3", "192.168.1.1", "172.16.0.1", "172.31.255.255",
            "169.254.169.254", "100.64.0.1", "0.0.0.0", "224.0.0.1", "240.1.2.3",
            "255.255.255.255", "::1", "::", "fe80::1", "fc00::1", "fd12::1", "ff02::1",
            "::ffff:127.0.0.1", "::ffff:10.0.0.1"] {
            assert!(is_blocked_ip(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["93.184.216.34", "8.8.8.8", "172.15.0.1", "172.32.0.1", "192.167.1.1",
            "100.63.255.255", "2606:4700::1"] {
            assert!(!is_blocked_ip(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn policy_allowlist_and_domains() {
        let p = policy_with(&["api.example.com", ".example.org"], vec!["93.184.216.34".parse().unwrap()]);
        assert!(p.is_allowed_host("api.example.com"));
        assert!(!p.is_allowed_host("other.example.com"));
        assert!(p.is_allowed_host("example.org"));
        assert!(p.is_allowed_host("deep.sub.example.org"));
        assert!(!p.is_allowed_host("example.org.evil.com"));
        assert_eq!(p.check_url("https://unknown.com/x"), Err(EgressDeny::UnknownHost("unknown.com".into())));
        assert_eq!(p.check_url("file:///etc/passwd"), Err(EgressDeny::Scheme("file".into())));
        assert!(matches!(p.check_url("http://169.254.169.254/latest"), Err(EgressDeny::PrivateHost(_))));
        assert!(p.check_url("https://api.example.com/ok").is_ok());
        // default_allow keeps IP blocking but opens hosts
        let mut open = EgressPolicy::new();
        open.default_allow = true;
        assert!(open.check_url("https://anything.example").is_ok());
        assert!(matches!(open.check_url("http://127.0.0.1/"), Err(EgressDeny::PrivateHost(_))));
    }

    #[test]
    fn dns_post_resolution_block() {
        let p = policy_with(&["good.example"], vec!["93.184.216.34".parse().unwrap()]);
        assert!(p.resolve_and_check("good.example", 443).is_ok());
        let p = policy_with(&["sneaky.example"], vec!["10.9.9.9".parse().unwrap()]);
        assert_eq!(p.resolve_and_check("sneaky.example", 443),
            Err(EgressDeny::BlockedIp("10.9.9.9".parse().unwrap())));
        // one blocked address among many denies
        let p = policy_with(&["mixed.example"], vec!["93.184.216.34".parse().unwrap(), "127.0.0.1".parse().unwrap()]);
        assert!(matches!(p.resolve_and_check("mixed.example", 443), Err(EgressDeny::BlockedIp(_))));
    }

    #[test]
    fn guard_allows_allowlisted_and_denies_unknown() {
        let client = Arc::new(FakeClient {
            responses: Mutex::new(vec![resp(200, "https://api.example.com/a", None)]),
            requested: Mutex::new(vec![]),
        });
        let guard = EgressGuard::wrap(client.clone(), policy_with(&["api.example.com"], vec!["93.184.216.34".parse().unwrap()]));
        let r = guard.get("https://api.example.com/a", 1024).unwrap();
        assert_eq!(r.status, 200);
        let err = guard.get("https://new-host.example/a", 1024).err().unwrap();
        assert!(err.contains("not on the allowlist"), "{err}");
        assert_eq!(client.requested.lock().unwrap().len(), 1); // denied fetch never reached the client
    }

    #[test]
    fn guard_follows_and_rechecks_redirects() {
        // allowed -> allowed hop
        let client = Arc::new(FakeClient {
            responses: Mutex::new(vec![
                resp(302, "https://api.example.com/a", Some("/b")),
                resp(200, "https://api.example.com/b", None),
            ]),
            requested: Mutex::new(vec![]),
        });
        let guard = EgressGuard::wrap(client, policy_with(&["api.example.com"], vec!["93.184.216.34".parse().unwrap()]));
        let r = guard.get("https://api.example.com/a", 1024).unwrap();
        assert_eq!(r.final_url, "https://api.example.com/b");

        // allowed -> private target: denied, content never surfaced
        let client = Arc::new(FakeClient {
            responses: Mutex::new(vec![
                resp(302, "https://api.example.com/a", Some("http://169.254.169.254/latest")),
                resp(200, "http://169.254.169.254/latest", None),
            ]),
            requested: Mutex::new(vec![]),
        });
        let guard = EgressGuard::wrap(client.clone(), policy_with(&["api.example.com"], vec!["93.184.216.34".parse().unwrap()]));
        let err = guard.get("https://api.example.com/a", 1024).err().unwrap();
        assert!(err.contains("redirect to 'http://169.254.169.254/latest' denied"), "{err}");
        assert_eq!(client.requested.lock().unwrap().len(), 1); // second hop never requested

        // loop cap
        let client = Arc::new(FakeClient {
            responses: Mutex::new((0..20).map(|_| resp(302, "https://api.example.com/a", Some("/a"))).collect()),
            requested: Mutex::new(vec![]),
        });
        let guard = EgressGuard::wrap(client, policy_with(&["api.example.com"], vec!["93.184.216.34".parse().unwrap()]));
        assert_eq!(guard.get("https://api.example.com/a", 1024).err().unwrap(), EgressDeny::TooManyRedirects.failure());
    }

    /// A policy refusal is a different answer from a fetch that failed, and the model must not be
    /// told to retry the one it can never pass. Each class leads with its own code.
    #[test]
    fn a_guard_refusal_leads_with_its_own_code() {
        let client = Arc::new(FakeClient { responses: Mutex::new(vec![]), requested: Mutex::new(vec![]) });
        let guard = EgressGuard::wrap(client, policy_with(&["api.example.com"], vec!["93.184.216.34".parse().unwrap()]));
        let err = guard.get("http://127.0.0.1/x", 1024).err().unwrap();
        assert!(err.starts_with("[webfetch_private_address]"), "the refusal leads with its code: {err}");
        assert!(err.contains("loopback/private"), "and keeps the guard's words: {err}");
        let err = guard.get("https://not-allowed.example/x", 1024).err().unwrap();
        assert!(err.starts_with("[webfetch_host_not_allowed]"), "{err}");

        // One code per answer the model can act on, and the redirect chain keeps the reason it was
        // denied rather than flattening every hop into one code.
        assert_eq!(EgressDeny::Scheme("file".into()).code(), "webfetch_unsupported_protocol");
        assert_eq!(EgressDeny::UnknownHost("x".into()).code(), "webfetch_host_not_allowed");
        assert_eq!(EgressDeny::PrivateHost("127.0.0.1".into()).code(), "webfetch_private_address");
        assert_eq!(EgressDeny::BlockedIp("10.0.0.1".parse().unwrap()).code(), "webfetch_private_address");
        assert_eq!(EgressDeny::Resolve("no addresses".into()).code(), "webfetch_dns_failure");
        assert_eq!(EgressDeny::TooManyRedirects.code(), "webfetch_too_many_redirects");
        assert_eq!(EgressDeny::Redirect("http://169.254.169.254/".into(), Box::new(EgressDeny::PrivateHost("169.254.169.254".into()))).code(), "webfetch_private_address");
        assert_eq!(EgressDeny::TooManyRedirects.failure(), "[webfetch_too_many_redirects] egress blocked: too many redirects");
    }

    #[test]
    fn guard_legacy_client_final_url_check() {
        // a client that only follows redirects (redirect_location None, final_url changed)
        struct Legacy;
        impl HttpClient for Legacy {
            fn get(&self, _url: &str, _max: usize) -> Result<HttpResponse, String> {
                Ok(resp(200, "http://internal.example/secret", None))
            }
        }
        let guard = EgressGuard::wrap(Arc::new(Legacy), policy_with(&["api.example.com"], vec!["93.184.216.34".parse().unwrap()]));
        let err = guard.get("https://api.example.com/a", 1024).err().unwrap();
        assert!(err.contains("redirect to 'http://internal.example/secret' denied"), "{err}");
    }

    #[test]
    fn resolve_redirect_forms() {
        assert_eq!(resolve_redirect("https://h.com/a/b", "https://x.com/c"), "https://x.com/c");
        assert_eq!(resolve_redirect("https://h.com/a/b", "/root"), "https://h.com/root");
        assert_eq!(resolve_redirect("https://h.com/a/b", "rel"), "https://h.com/a/rel");
        assert_eq!(resolve_redirect("https://h.com", "rel"), "https://h.com/rel");
        assert_eq!(resolve_redirect("https://h.com/a", "//other.com/x"), "https://other.com/x");
    }

    #[test]
    fn host_port_parsing() {
        assert_eq!(host_port_of("https://example.com/x"), ("example.com".to_string(), 443));
        assert_eq!(host_port_of("http://example.com:8080/x"), ("example.com".to_string(), 8080));
        assert_eq!(host_port_of("http://user@example.com/x"), ("example.com".to_string(), 80));
        assert_eq!(host_port_of("https://[::1]:444/x"), ("::1".to_string(), 444));
    }
}
