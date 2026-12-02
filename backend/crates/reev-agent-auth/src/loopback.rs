//! Minimal std-only loopback listener for the OAuth redirect (`127.0.0.1`, path `/auth/callback`).
//! Use it where the browser and this code run on the same machine (desktop, or the hub on the user's PC).
//! On Android the Flutter app should host the listener (or use the paste-the-URL fallback) and post the
//! full callback URL to `ChatGpt::complete`.
use crate::error::{AuthError, Result};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

pub struct LoopbackListener {
    listener: TcpListener,
    port: u16,
}

const OK_PAGE: &str = "<html><body style=\"font-family:sans-serif\"><h3>Signed in</h3>You can close this tab and return to the app.</body></html>";
const ERR_PAGE: &str = "<html><body style=\"font-family:sans-serif\"><h3>Sign-in failed</h3>Return to the app and try again.</body></html>";

impl LoopbackListener {
    /// `port` 0 = pick a free port. (Codex uses 1455; the new flow lets the port vary.)
    pub fn bind(port: u16) -> Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| AuthError::Network(e.to_string()))?;
        listener.set_nonblocking(true).map_err(|e| AuthError::Network(e.to_string()))?;
        let port = listener.local_addr().map_err(|e| AuthError::Network(e.to_string()))?.port();
        Ok(LoopbackListener { listener, port })
    }
    pub fn port(&self) -> u16 {
        self.port
    }
    pub fn redirect_uri(&self) -> String {
        format!("http://127.0.0.1:{}/auth/callback", self.port)
    }

    /// Wait for the redirect; returns the request target (`/auth/callback?code=...&state=...`).
    /// Other paths get 404 and are ignored.
    pub fn wait_for_callback(&self, timeout: Duration) -> Result<String> {
        let end = Instant::now() + timeout;
        loop {
            match self.listener.accept() {
                Ok((mut s, _)) => {
                    if let Some(target) = handle(&mut s) {
                        return Ok(target);
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if Instant::now() > end {
                        return Err(AuthError::Network("timed out waiting for the browser callback".into()));
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => return Err(AuthError::Network(e.to_string())),
            }
        }
    }
}

fn handle(s: &mut TcpStream) -> Option<String> {
    s.set_nonblocking(false).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    let mut buf = [0u8; 8192];
    let n = s.read(&mut buf).ok()?;
    let req = String::from_utf8_lossy(&buf[..n]);
    let target = req.lines().next()?.split_whitespace().nth(1)?.to_string();
    let (path, q) = target.split_once('?').unwrap_or((&target, ""));
    if path != "/auth/callback" {
        let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nNot found");
        return None;
    }
    let failed = q.contains("error=") || !q.contains("code=");
    let body = if failed { ERR_PAGE } else { OK_PAGE };
    let status = if failed { "400 Bad Request" } else { "200 OK" };
    let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    Some(target)
}
