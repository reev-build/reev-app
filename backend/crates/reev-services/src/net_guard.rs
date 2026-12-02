//! One SSRF block list for every outbound fetch that carries user/agent-chosen URLs (threat model F1/F4).
//! `GuardedResolver` plugs into `ureq::AgentBuilder::resolver`: it resolves once, drops nothing silently
//! (any blocked address fails the whole lookup, so a mixed public/private answer cannot sneak through) and
//! returns exactly the verified addresses that ureq then connects to. There is no second lookup, so DNS
//! rebinding between "check" and "connect" is impossible, while SNI/Host stay the original name.
//! Mirrors `reev-agent-tools::egress::is_blocked_ip` (that crate depends on this one's dependants, so the
//! list lives here; keep them identical, tests below pin the shared cases).
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs};

/// Loopback, private, link-local, CGNAT, multicast, reserved. IPv4-mapped IPv6 is unwrapped first.
pub fn is_blocked_ip(ip: IpAddr) -> bool {
    let v4 = match ip {
        IpAddr::V4(v4) => v4,
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(m) => m,
            None => {
                return v6.is_loopback()
                    || v6.is_unspecified()
                    || v6.is_multicast()
                    || (v6.segments()[0] & 0xffc0) == 0xfe80
                    || (v6.segments()[0] & 0xfe00) == 0xfc00
            }
        },
    };
    let o = v4.octets();
    v4.is_loopback()
        || v4.is_unspecified()
        || v4.is_multicast()
        || v4.is_broadcast()
        || o[0] == 10
        || (o[0] == 100 && (64..=127).contains(&o[1]))
        || (o[0] == 169 && o[1] == 254)
        || (o[0] == 172 && (16..=31).contains(&o[1]))
        || (o[0] == 192 && o[1] == 168)
        || o[0] >= 240
        || v4 == Ipv4Addr::new(192, 0, 0, 0)
}

/// Literal-host check before any lookup: names that are local by definition and IP literals (incl. `[::ffff:..]`).
pub fn blocked_host_literal(host: &str) -> bool {
    let h = host.trim().trim_matches(|c| c == '[' || c == ']').trim_end_matches('.').to_ascii_lowercase();
    if h == "localhost" || h.ends_with(".localhost") || h.ends_with(".local") || h.ends_with(".internal") {
        return true;
    }
    match h.parse::<IpAddr>() {
        Ok(ip) => is_blocked_ip(ip),
        Err(_) => false,
    }
}

/// Opt-in SSRF guard configuration for fetches whose URL is user- or config-supplied
/// (e.g. model provider base URLs). Hub wiring passes this when constructing a guarded
/// client; the default (empty) blocks every local/private address.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NetGuardConfig {
    /// Hosts that MAY resolve to local/private addresses: exact hostname (case-insensitive,
    /// trailing dot ignored) or an exact IP literal. Use for intentional local providers
    /// (a home Ollama at "ollama.lan" or "192.168.1.10"). Never a wildcard or suffix match:
    /// "example.com" does not allow "evil-example.com" or subdomains.
    #[serde(default)]
    pub allow_local: Vec<String>,
}
impl NetGuardConfig {
    fn normalize(h: &str) -> String {
        h.trim().trim_matches(|c| c == '[' || c == ']').trim_end_matches('.').to_ascii_lowercase()
    }
    /// Whether this host (without port) is on the allow_local list.
    pub fn allows(&self, host: &str) -> bool {
        let h = Self::normalize(host);
        self.allow_local.iter().any(|e| Self::normalize(e) == h)
    }
}

pub struct GuardedResolver {
    /// Test hook only.
    pub allow_private: bool,
    /// Opt-in allow-list (see NetGuardConfig).
    pub allow_local: Vec<String>,
}
impl GuardedResolver {
    pub fn new() -> Self { Self { allow_private: false, allow_local: vec![] } }
    pub fn with_config(config: NetGuardConfig) -> Self { Self { allow_private: false, allow_local: config.allow_local } }
    /// Resolve `host:port` and verify every address.
    pub fn resolve_checked(&self, netloc: &str) -> io::Result<Vec<SocketAddr>> {
        let addrs: Vec<SocketAddr> = netloc.to_socket_addrs()?.collect();
        if addrs.is_empty() {
            return Err(io::Error::new(io::ErrorKind::NotFound, "no address"));
        }
        if !self.allow_private && addrs.iter().any(|a| is_blocked_ip(a.ip())) {
            let host = netloc.rsplit_once(':').map(|(h, _)| h).unwrap_or(netloc);
            let allowed = NetGuardConfig { allow_local: self.allow_local.clone() }.allows(host);
            if !allowed {
                return Err(io::Error::new(io::ErrorKind::PermissionDenied, "blocked host"));
            }
        }
        Ok(addrs)
    }
}
impl Default for GuardedResolver { fn default() -> Self { Self::new() } }
impl ureq::Resolver for GuardedResolver {
    fn resolve(&self, netloc: &str) -> io::Result<Vec<SocketAddr>> { self.resolve_checked(netloc) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ip(s: &str) -> IpAddr { s.parse().unwrap() }
    #[test]
    fn blocks_mapped_and_reserved() {
        for s in ["127.0.0.1", "::1", "::ffff:127.0.0.1", "::ffff:7f00:1", "::ffff:169.254.169.254", "::ffff:c0a8:101", "10.1.2.3", "100.64.0.1", "172.20.0.1", "192.168.1.1", "fe80::1", "fc00::1", "ff02::1", "0.0.0.0", "240.0.0.1"] {
            assert!(is_blocked_ip(ip(s)), "{s}");
        }
        for s in ["8.8.8.8", "1.1.1.1", "2606:4700:4700::1111", "172.32.0.1"] {
            assert!(!is_blocked_ip(ip(s)), "{s}");
        }
    }
    #[test]
    fn literal_hosts() {
        for h in ["localhost", "LOCALHOST.", "a.localhost", "printer.local", "[::ffff:7f00:1]", "169.254.169.254", "metadata.internal"] {
            assert!(blocked_host_literal(h), "{h}");
        }
        assert!(!blocked_host_literal("example.com"));
        assert!(!blocked_host_literal("8.8.8.8"));
    }
    #[test]
    fn resolver_refuses_private_answers_and_pins_what_it_returns() {
        let r = GuardedResolver::new();
        assert_eq!(r.resolve_checked("127.0.0.1:80").unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(r.resolve_checked("localhost:80").unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(r.resolve_checked("8.8.8.8:443").unwrap(), vec!["8.8.8.8:443".parse().unwrap()]);
        assert!(GuardedResolver { allow_private: true, allow_local: vec![] }.resolve_checked("127.0.0.1:80").is_ok());
    }

    #[test]
    fn allow_local_opts_in_exact_hosts_only() {
        let cfg = NetGuardConfig { allow_local: vec!["Ollama.LAN.".into(), "192.168.1.10".into(), "[::1]".into()] };
        assert!(cfg.allows("ollama.lan"));
        assert!(cfg.allows("192.168.1.10"));
        assert!(cfg.allows("::1"));
        assert!(!cfg.allows("evil-ollama.lan"));
        assert!(!cfg.allows("sub.ollama.lan"));
        assert!(!cfg.allows("192.168.1.11"));
        // resolver honors the list for a literal blocked address
        let r = GuardedResolver::with_config(NetGuardConfig { allow_local: vec!["127.0.0.1".into()] });
        assert!(r.resolve_checked("127.0.0.1:11434").is_ok());
        let r2 = GuardedResolver::with_config(NetGuardConfig { allow_local: vec![] });
        assert!(r2.resolve_checked("127.0.0.1:11434").is_err());
        // config round-trips as JSON for the hub wiring
        let cfg: NetGuardConfig = serde_json::from_str(r#"{"allow_local":["ollama.lan"]}"#).unwrap();
        assert!(cfg.allows("ollama.lan"));
    }
}
