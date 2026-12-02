//! Transport timings for the request recorder: `connect_ms` (0 when the connection is warm or unknown) and `ttfb_ms`
//! (request sent to first response byte). `ConnectProbe` measures DNS + TCP connect once per host; the first request to
//! a host is charged that cost, later ones report 0 (the pool keeps the connection warm). TLS time is not included:
//! the probe is a plain TCP connect, which is what moves with the network (cellular vs Wi-Fi).
use std::collections::HashMap;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Timings {
    pub connect_ms: u64,
    pub ttfb_ms: u64,
    pub total_ms: u64,
    pub attempts: u32,
}

/// `host:port` of an http(s) base URL; default ports 80/443. `None` for anything else.
pub fn host_port(url: &str) -> Option<(String, u16)> {
    let (scheme, rest) = url.split_once("://")?;
    let default = match scheme.to_ascii_lowercase().as_str() { "https" => 443, "http" => 80, _ => return None };
    let auth = rest.split(['/', '?', '#']).next()?;
    let auth = auth.rsplit_once('@').map_or(auth, |x| x.1);
    if auth.is_empty() { return None; }
    if let Some(v6) = auth.strip_prefix('[') {
        let (h, tail) = v6.split_once(']')?;
        let port = tail.strip_prefix(':').map_or(Some(default), |p| p.parse().ok())?;
        return Some((h.to_string(), port));
    }
    match auth.rsplit_once(':') {
        Some((h, p)) => Some((h.to_string(), p.parse().ok()?)),
        None => Some((auth.to_string(), default)),
    }
}

#[derive(Default)]
pub struct ConnectProbe {
    seen: Mutex<HashMap<String, u64>>,
}
impl ConnectProbe {
    pub fn new() -> Self { Self::default() }
    /// Connect cost to charge this request: the measured ms (at least 1) the first time a host is seen, 0 afterwards.
    /// A failed or unparseable probe is also remembered and charges 0 (unknown), so a dead host is never probed twice.
    pub fn probe_connect(&self, base_url: &str) -> u64 {
        let Some((host, port)) = host_port(base_url) else { return 0 };
        let key = format!("{}:{port}", host.to_ascii_lowercase());
        {
            let mut m = self.seen.lock().unwrap_or_else(|e| e.into_inner());
            if m.contains_key(&key) { return 0; }
            m.insert(key.clone(), 0); // reserve first: concurrent callers do not probe the same host twice
        }
        let t = Instant::now();
        let ok = (host.as_str(), port).to_socket_addrs().ok().and_then(|mut a| a.find_map(|addr| TcpStream::connect_timeout(&addr, Duration::from_secs(3)).ok())).is_some();
        let ms = if ok { (t.elapsed().as_millis() as u64).max(1) } else { 0 };
        self.seen.lock().unwrap_or_else(|e| e.into_inner()).insert(key, ms);
        ms
    }
    /// Measured connect time per host (what the first request paid). Hosts that failed show 0.
    pub fn measured(&self) -> HashMap<String, u64> { self.seen.lock().unwrap_or_else(|e| e.into_inner()).clone() }
    /// Forget a host (network change: the pool is cold again).
    pub fn reset(&self) { self.seen.lock().unwrap_or_else(|e| e.into_inner()).clear(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn host_port_parsing() {
        assert_eq!(host_port("https://api.z.ai/api/anthropic"), Some(("api.z.ai".into(), 443)));
        assert_eq!(host_port("http://127.0.0.1:11434/v1"), Some(("127.0.0.1".into(), 11434)));
        assert_eq!(host_port("https://user:pw@open.bigmodel.cn:8443/x?y#z"), Some(("open.bigmodel.cn".into(), 8443)));
        assert_eq!(host_port("http://[::1]:8080/v1"), Some(("::1".into(), 8080)));
        assert_eq!(host_port("ftp://x"), None);
        assert_eq!(host_port("nonsense"), None);
    }
    #[test]
    fn probe_charges_the_first_request_only() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", l.local_addr().unwrap());
        let p = ConnectProbe::new();
        assert!(p.probe_connect(&url) >= 1);
        assert_eq!(p.probe_connect(&url), 0);
        assert_eq!(p.probe_connect(&url.replace("/v1", "/other")), 0, "same host and port");
        assert_eq!(p.measured().len(), 1);
        p.reset();
        assert!(p.probe_connect(&url) >= 1, "cold again after a network change");
        assert_eq!(p.probe_connect("not a url"), 0);
    }
    #[test]
    fn dead_host_is_probed_once_and_reports_unknown() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        drop(l);
        let p = ConnectProbe::new();
        assert_eq!(p.probe_connect(&url), 0);
        assert_eq!(p.measured().values().copied().collect::<Vec<_>>(), vec![0]);
    }
}
