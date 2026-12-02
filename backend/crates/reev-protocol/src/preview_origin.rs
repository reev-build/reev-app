//! Separate, tokenless origin for workspace HTML previews (threat model F5).
//! Previews are agent/app-written active content, so they never share an origin with the hub: this
//! listener binds its own loopback port, has no RPC/API routes, and no token (nothing ambient to steal).
//! Access is by unguessable per-preview capability URLs `/p/<cap>` minted by the authenticated hub
//! (`mint`), valid for a TTL; the path is re-checked against the workspace roots on every request.
//! Responses are sandboxed (`CSP: sandbox`), `nosniff`, no referrer. Host header must be this listener.
use crate::http_routes::{workspace_html, HttpOptions, Resp};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const PREVIEW_TTL: Duration = Duration::from_secs(3600);
const MAX_CAPS: usize = 256;

pub struct PreviewOrigin {
    addr: SocketAddr,
    caps: Mutex<HashMap<String, (String, Instant)>>,
    ttl: Duration,
}

fn cap() -> String {
    // 128 random bits from the OS
    let mut b = [0u8; 16];
    getrandom_fill(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn getrandom_fill(b: &mut [u8]) {
    use std::io::Read as _;
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(b)).expect("OS randomness unavailable");
}

impl PreviewOrigin {
    /// Bind 127.0.0.1:`port` (0 = ephemeral) and serve in background threads.
    pub fn start(port: u16, opts: HttpOptions) -> std::io::Result<Arc<Self>> {
        Self::start_with_ttl(port, opts, PREVIEW_TTL)
    }
    pub fn start_with_ttl(port: u16, opts: HttpOptions, ttl: Duration) -> std::io::Result<Arc<Self>> {
        let l = TcpListener::bind(("127.0.0.1", port))?;
        let me = Arc::new(Self { addr: l.local_addr()?, caps: Mutex::new(HashMap::new()), ttl });
        let (m2, opts) = (me.clone(), Arc::new(opts));
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let (m, o) = (m2.clone(), opts.clone());
                std::thread::spawn(move || m.handle(s, &o));
            }
        });
        Ok(me)
    }
    pub fn port(&self) -> u16 { self.addr.port() }

    /// Mint a capability URL for `path` (must be an allowed html path). Returns `http://127.0.0.1:<port>/p/<cap>`.
    pub fn mint(&self, path: &str, opts: &HttpOptions) -> Result<String, &'static str> {
        if !crate::http_routes::is_allowed_html_path(path, opts) {
            return Err("path outside workspace roots");
        }
        let now = Instant::now();
        let mut c = self.caps.lock().unwrap_or_else(|e| e.into_inner());
        c.retain(|_, (_, t)| now.duration_since(*t) < self.ttl);
        if c.len() >= MAX_CAPS {
            if let Some(k) = c.iter().min_by_key(|(_, (_, t))| *t).map(|(k, _)| k.clone()) { c.remove(&k); }
        }
        let k = cap();
        c.insert(k.clone(), (path.to_string(), now));
        Ok(format!("http://127.0.0.1:{}/p/{k}", self.addr.port()))
    }
    pub fn revoke_all(&self) { self.caps.lock().unwrap_or_else(|e| e.into_inner()).clear(); }

    /// Pure routing, exposed for tests. `head` is the raw request head.
    pub fn route(&self, head: &str, opts: &HttpOptions) -> Resp {
        let mut lines = head.split("\r\n");
        let first = lines.next().unwrap_or("");
        let mut p = first.split(' ');
        let (method, target) = (p.next().unwrap_or(""), p.next().unwrap_or(""));
        let host = lines.filter_map(|l| l.split_once(':')).find(|(k, _)| k.trim().eq_ignore_ascii_case("host")).map(|(_, v)| v.trim().to_ascii_lowercase());
        let port = self.addr.port();
        if !matches!(host.as_deref(), Some(h) if h == format!("127.0.0.1:{port}") || h == format!("localhost:{port}")) {
            return Resp { status: 403, headers: vec![], body: b"forbidden".to_vec() };
        }
        if method != "GET" {
            return Resp { status: 405, headers: vec![], body: b"method not allowed".to_vec() };
        }
        let path = target.split(['?', '#']).next().unwrap_or("");
        let Some(k) = path.strip_prefix("/p/").filter(|k| k.len() == 32 && k.bytes().all(|c| c.is_ascii_hexdigit())) else {
            return Resp { status: 404, headers: vec![], body: b"not found".to_vec() };
        };
        let file = {
            let c = self.caps.lock().unwrap_or_else(|e| e.into_inner());
            c.get(k).filter(|(_, t)| t.elapsed() < self.ttl).map(|(f, _)| f.clone())
        };
        let Some(file) = file else { return Resp { status: 404, headers: vec![], body: b"not found".to_vec() } };
        let mut r = workspace_html(&file, opts);
        r.headers.retain(|(k, _)| !k.eq_ignore_ascii_case("content-security-policy"));
        r.headers.push(("content-security-policy".into(), "sandbox allow-scripts allow-forms allow-popups".into()));
        r.headers.push(("x-content-type-options".into(), "nosniff".into()));
        r.headers.push(("referrer-policy".into(), "no-referrer".into()));
        r
    }

    fn handle(&self, mut s: TcpStream, opts: &HttpOptions) {
        let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
        let mut buf = Vec::new();
        let mut tmp = [0u8; 1024];
        while !buf.windows(4).any(|w| w == b"\r\n\r\n") && buf.len() < 16 * 1024 {
            match s.read(&mut tmp) { Ok(0) | Err(_) => return, Ok(n) => buf.extend_from_slice(&tmp[..n]) }
        }
        let r = self.route(&String::from_utf8_lossy(&buf), opts);
        let mut out = format!("HTTP/1.1 {} X\r\n", r.status).into_bytes();
        for (k, v) in &r.headers { out.extend_from_slice(format!("{k}: {v}\r\n").as_bytes()); }
        out.extend_from_slice(format!("content-length: {}\r\nconnection: close\r\n\r\n", r.body.len()).as_bytes());
        out.extend_from_slice(&r.body);
        let _ = s.write_all(&out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup(ttl: Duration) -> (std::path::PathBuf, HttpOptions, Arc<PreviewOrigin>) {
        let d = std::env::temp_dir().join(format!("reev-prev-{}-{}", std::process::id(), ttl.as_millis()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.html"), "<h1>hi</h1>").unwrap();
        std::fs::write(d.join("secret.txt"), "nope").unwrap();
        let o = HttpOptions { roots: vec![d.clone()], ..Default::default() };
        let p = PreviewOrigin::start_with_ttl(0, o.clone(), ttl).unwrap();
        (d, o, p)
    }
    fn get(p: &PreviewOrigin, o: &HttpOptions, target: &str, host: &str) -> Resp {
        p.route(&format!("GET {target} HTTP/1.1\r\nHost: {host}\r\n\r\n"), o)
    }

    #[test]
    fn serves_minted_capability_sandboxed_and_tokenless() {
        let (d, o, p) = setup(PREVIEW_TTL);
        let url = p.mint(d.join("a.html").to_str().unwrap(), &o).unwrap();
        let path = url.split_once(&format!(":{}", p.port())).unwrap().1.to_string();
        let r = get(&p, &o, &path, &format!("127.0.0.1:{}", p.port()));
        assert_eq!(r.status, 200);
        assert_eq!(r.body, b"<h1>hi</h1>");
        assert!(r.header("content-security-policy").unwrap().starts_with("sandbox"));
        // real socket round trip, no Authorization anywhere
        let mut s = TcpStream::connect(("127.0.0.1", p.port())).unwrap();
        write!(s, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n", p.port()).unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        assert!(out.starts_with("HTTP/1.1 200") && out.contains("<h1>hi</h1>"));
    }
    #[test]
    fn refuses_guessing_other_routes_hosts_and_non_html() {
        let (d, o, p) = setup(PREVIEW_TTL);
        let host = format!("127.0.0.1:{}", p.port());
        assert_eq!(get(&p, &o, "/p/00000000000000000000000000000000", &host).status, 404);
        assert_eq!(get(&p, &o, "/api/v1/workspace-html?path=/etc/passwd.html", &host).status, 404);
        assert_eq!(get(&p, &o, "/p/x", &host).status, 404);
        assert!(p.mint(d.join("secret.txt").to_str().unwrap(), &o).is_err());
        assert!(p.mint("/etc/hosts.html", &o).is_err());
        let url = p.mint(d.join("a.html").to_str().unwrap(), &o).unwrap();
        let path = url.split_once(&format!(":{}", p.port())).unwrap().1.to_string();
        assert_eq!(get(&p, &o, &path, "evil.example:80").status, 403, "DNS-rebinding host");
        assert_eq!(p.route(&format!("POST {path} HTTP/1.1\r\nHost: {host}\r\n\r\n"), &o).status, 405);
        p.revoke_all();
        assert_eq!(get(&p, &o, &path, &host).status, 404);
    }
    #[test]
    fn capability_expires() {
        let (d, o, p) = setup(Duration::from_millis(1));
        let url = p.mint(d.join("a.html").to_str().unwrap(), &o).unwrap();
        let path = url.split_once(&format!(":{}", p.port())).unwrap().1.to_string();
        std::thread::sleep(Duration::from_millis(10));
        assert_eq!(get(&p, &o, &path, &format!("127.0.0.1:{}", p.port())).status, 404);
    }
}
