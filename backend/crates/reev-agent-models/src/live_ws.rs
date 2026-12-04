//! Blocking WebSocket transport for Gemini Live: tungstenite over rustls (ring provider, webpki roots), no tokio, no
//! OpenSSL. The calling thread reads with a short socket timeout so cancel is honoured within about a second.
use crate::types::CancelToken;

pub struct LiveRequest<'a> {
    pub url: &'a str,
    /// Handshake headers (auth). Content-type/accept are not wanted here.
    pub headers: &'a [(String, String)],
    /// First frame (`{"setup":..}`).
    pub setup: &'a str,
    /// Sent after the server answers `setupComplete` (`{"clientContent":..}`).
    pub content: &'a str,
}

#[derive(Debug)]
pub enum LiveError {
    /// Handshake answered with an HTTP error status.
    Http { status: u16, body: String },
    /// The server closed the socket (code, reason) or it ended without a close frame (code 1006).
    Closed { code: u16, reason: String },
    Io(String),
    Cancelled,
}

pub struct TungsteniteTransport {
    pub connect_timeout: std::time::Duration,
    /// Max silence between server frames.
    pub idle_timeout: std::time::Duration,
}
impl Default for TungsteniteTransport {
    fn default() -> Self { Self { connect_timeout: std::time::Duration::from_secs(20), idle_timeout: std::time::Duration::from_secs(180) } }
}

pub trait LiveTransport: Send + Sync {
    /// Run one turn: send setup, wait for `setupComplete`, send the content, hand every server frame to `on_frame`
    /// (`Ok(true)` = turn finished, close and return). `on_tick` runs on each quiet read (about half a second without a
    /// frame); `true` ends the turn cleanly (a model waiting for a tool result sends nothing more).
    fn run(&self, req: &LiveRequest, cancel: &CancelToken, on_frame: &mut dyn FnMut(&str) -> Result<bool, crate::types::ModelError>, on_tick: &mut dyn FnMut() -> bool) -> Result<(), RunError>;
}
#[derive(Debug)]
pub enum RunError {
    Live(LiveError),
    Model(crate::types::ModelError),
}


#[cfg(feature = "net")]
mod imp {
use super::*;
use crate::types::CancelToken;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tungstenite::{client::IntoClientRequest, handshake::HandshakeError, Message};

enum Stream {
    Plain(TcpStream),
    Tls(Box<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>),
}
impl Stream {
    fn tcp(&self) -> &TcpStream { match self { Stream::Plain(s) => s, Stream::Tls(s) => &s.sock } }
}
impl Read for Stream {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { match self { Stream::Plain(s) => s.read(b), Stream::Tls(s) => s.read(b) } }
}
impl Write for Stream {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { match self { Stream::Plain(s) => s.write(b), Stream::Tls(s) => s.write(b) } }
    fn flush(&mut self) -> std::io::Result<()> { match self { Stream::Plain(s) => s.flush(), Stream::Tls(s) => s.flush() } }
}


fn tls_config() -> Arc<rustls::ClientConfig> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let cfg = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("ring provider supports the default protocol versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
    Arc::new(cfg)
}

fn io(e: impl std::fmt::Display) -> RunError { RunError::Live(LiveError::Io(e.to_string())) }

impl TungsteniteTransport {
    fn connect(&self, url: &str) -> Result<Stream, RunError> {
        let uri: tungstenite::http::Uri = url.parse().map_err(|e| io(format!("bad url: {e}")))?;
        let tls = match uri.scheme_str() { Some("wss") => true, Some("ws") => false, other => return Err(io(format!("unsupported scheme {other:?}"))) };
        let host = uri.host().ok_or_else(|| io("url has no host"))?.to_string();
        let port = uri.port_u16().unwrap_or(if tls { 443 } else { 80 });
        let addr = (host.as_str(), port).to_socket_addrs().map_err(io)?.next().ok_or_else(|| io(format!("cannot resolve {host}")))?;
        let tcp = TcpStream::connect_timeout(&addr, self.connect_timeout).map_err(io)?;
        let _ = tcp.set_nodelay(true);
        tcp.set_read_timeout(Some(Duration::from_millis(500))).map_err(io)?;
        tcp.set_write_timeout(Some(Duration::from_secs(60))).map_err(io)?;
        if !tls { return Ok(Stream::Plain(tcp)); }
        let name = rustls::pki_types::ServerName::try_from(host.clone()).map_err(|e| io(format!("bad host: {e}")))?;
        let conn = rustls::ClientConnection::new(tls_config(), name).map_err(io)?;
        Ok(Stream::Tls(Box::new(rustls::StreamOwned::new(conn, tcp))))
    }
}

type Ws = tungstenite::WebSocket<Stream>;

fn read_error(e: tungstenite::Error) -> RunError {
    match e {
        tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed => RunError::Live(LiveError::Closed { code: 1006, reason: String::new() }),
        tungstenite::Error::Http(r) => RunError::Live(LiveError::Http { status: r.status().as_u16(), body: r.body().as_ref().map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default() }),
        other => io(other),
    }
}

impl LiveTransport for TungsteniteTransport {
    fn run(&self, req: &LiveRequest, cancel: &CancelToken, on_frame: &mut dyn FnMut(&str) -> Result<bool, crate::types::ModelError>, on_tick: &mut dyn FnMut() -> bool) -> Result<(), RunError> {
        let mut request = req.url.into_client_request().map_err(io)?;
        for (k, v) in req.headers {
            let n = tungstenite::http::HeaderName::from_bytes(k.as_bytes()).map_err(io)?;
            let val = tungstenite::http::HeaderValue::from_str(v).map_err(io)?;
            request.headers_mut().insert(n, val);
        }
        let stream = self.connect(req.url)?;
        let started = Instant::now();
        let mut hs = tungstenite::client(request, stream);
        let mut ws: Ws = loop {
            match hs {
                Ok((ws, _)) => break ws,
                Err(HandshakeError::Interrupted(mid)) => {
                    if cancel.is_cancelled() { return Err(RunError::Live(LiveError::Cancelled)); }
                    if started.elapsed() > self.connect_timeout { return Err(io("websocket handshake timed out")); }
                    hs = mid.handshake();
                }
                Err(HandshakeError::Failure(e)) => return Err(read_error(e)),
            }
        };
        ws.send(Message::Text(req.setup.to_string())).map_err(read_error)?;
        let mut content_sent = false;
        let mut last = Instant::now();
        loop {
            if cancel.is_cancelled() { let _ = ws.close(None); return Err(RunError::Live(LiveError::Cancelled)); }
            let msg = match ws.read() {
                Ok(m) => m,
                Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                    if on_tick() { let _ = ws.close(None); let _ = ws.flush(); let _ = stream_shutdown(&ws); return Ok(()); }
                    if last.elapsed() > self.idle_timeout { return Err(io(format!("no data from Gemini Live for {}s", self.idle_timeout.as_secs()))); }
                    continue;
                }
                Err(e) => return Err(read_error(e)),
            };
            last = Instant::now();
            let text = match msg {
                Message::Text(t) => t,
                // Gemini Live sends its JSON messages as binary frames.
                Message::Binary(b) => String::from_utf8_lossy(&b).into_owned(),
                Message::Close(f) => {
                    let (code, reason) = f.map(|f| (u16::from(f.code), f.reason.to_string())).unwrap_or((1005, String::new()));
                    return Err(RunError::Live(LiveError::Closed { code, reason }));
                }
                _ => continue,
            };
            if !content_sent && text.contains("\"setupComplete\"") {
                content_sent = true;
                ws.send(Message::Text(req.content.to_string())).map_err(read_error)?;
            }
            match on_frame(&text) {
                Ok(true) => { let _ = ws.close(None); let _ = ws.flush(); let _ = stream_shutdown(&ws); return Ok(()); }
                Ok(false) => {}
                Err(e) => { let _ = ws.close(None); return Err(RunError::Model(e)); }
            }
        }
    }
}
fn stream_shutdown(ws: &Ws) -> std::io::Result<()> { ws.get_ref().tcp().shutdown(std::net::Shutdown::Both) }
}
