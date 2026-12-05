//! Blocking WebSocket transport for Gemini Live: tungstenite over rustls (ring provider, webpki roots), no tokio, no
//! OpenSSL. The calling thread reads with a short socket timeout so cancel is honoured within about a second.
//!
//! Two ways to use it. `run` is one short-lived socket for one model step (stateless, like the HTTP providers): setup ->
//! `setupComplete` -> one `clientContent` carrying the whole history -> frames until the step ends. `run_keep` and
//! `resume` are the reply-scoped path: the socket stays open between the steps of one reply, so the tool result goes
//! back on the same socket as a `toolResponse` instead of a new connection with a full history replay. `LiveSessions`
//! below is where those sockets wait between steps.
use crate::types::CancelToken;
use serde_json::Value;

pub struct LiveRequest<'a> {
    pub url: &'a str,
    /// Handshake headers (auth). Content-type/accept are not wanted here.
    pub headers: &'a [(String, String)],
    /// First frame (`{"setup":..}`).
    pub setup: &'a str,
    /// Sent after the server answers `setupComplete` (`{"clientContent":..}`).
    pub content: &'a str,
}

/// What `open` needs: the same connection a `run` would make, without a step's content frame.
pub struct LiveOpen<'a> {
    pub url: &'a str,
    pub headers: &'a [(String, String)],
    /// Sent by `open` itself (`{"setup":..}`).
    pub setup: &'a str,
}

/// One step on the Live transport.
pub enum Step<'a> {
    /// A fresh socket: the request, and whether the socket is kept open when the step ends.
    Fresh(&'a LiveRequest<'a>, bool),
    /// The parked socket of the same reply, continued with this frame (the `toolResponse` answering the model's call).
    Resume(&'a str),
}

#[derive(Debug)]
pub enum LiveError {
    /// Handshake answered with an HTTP error status.
    Http { status: u16, body: String },
    /// The server closed the socket (code, reason) or it ended without a close frame (code 1006).
    Closed { code: u16, reason: String },
    Io(String),
    Cancelled,
    /// This transport cannot keep a socket open between steps (`run_keep`/`resume` are not implemented).
    NoSessions,
}

pub struct TungsteniteTransport {
    pub connect_timeout: std::time::Duration,
    /// Max silence between server frames.
    pub idle_timeout: std::time::Duration,
}
impl Default for TungsteniteTransport {
    fn default() -> Self { Self { connect_timeout: std::time::Duration::from_secs(20), idle_timeout: std::time::Duration::from_secs(180) } }
}

/// An open WebSocket: send a frame, read the next one. `close` (or dropping it) ends the socket.
pub trait LiveSession: Send {
    fn send(&mut self, frame: &str) -> Result<(), RunError>;
    /// The next server frame, or `None` when nothing arrived within the transport's short read window (the caller decides
    /// whether the wait is over). Cancel is checked on every read.
    fn read(&mut self, cancel: &CancelToken) -> Result<Option<String>, RunError>;
    fn close(&mut self);
}

pub trait LiveTransport: Send + Sync {
    /// Run one turn: send setup, wait for `setupComplete`, send the content, hand every server frame to `on_frame`
    /// (`Ok(true)` = turn finished, close and return). `on_tick` runs on each quiet read (about half a second without a
    /// frame); `true` ends the turn cleanly (a model waiting for a tool result sends nothing more).
    fn run(&self, req: &LiveRequest, cancel: &CancelToken, on_frame: &mut dyn FnMut(&str) -> Result<bool, crate::types::ModelError>, on_tick: &mut dyn FnMut() -> bool) -> Result<(), RunError>;
    /// True when this transport can hold a socket open between steps.
    fn supports_sessions(&self) -> bool { false }
    /// Same as `run`, but hands the socket back still open when the step ends, so the rest of the reply can use it.
    fn run_keep(&self, req: &LiveRequest, cancel: &CancelToken, on_frame: &mut dyn FnMut(&str) -> Result<bool, crate::types::ModelError>, on_tick: &mut dyn FnMut() -> bool) -> Result<Box<dyn LiveSession>, RunError> {
        let _ = (req, cancel, on_frame, on_tick);
        Err(RunError::Live(LiveError::NoSessions))
    }
    /// Continue a kept socket: send `frame` and run one step on it.
    fn resume(&self, session: &mut (dyn LiveSession + Send), frame: &str, cancel: &CancelToken, on_frame: &mut dyn FnMut(&str) -> Result<bool, crate::types::ModelError>, on_tick: &mut dyn FnMut() -> bool) -> Result<(), RunError> {
        let _ = (session, frame, cancel, on_frame, on_tick);
        Err(RunError::Live(LiveError::NoSessions))
    }
}
#[derive(Debug)]
pub enum RunError {
    Live(LiveError),
    Model(crate::types::ModelError),
}

/// A socket waiting for the next step of its reply, and what it was opened with.
pub struct Parked {
    pub session: Box<dyn LiveSession>,
    /// History fingerprint when the socket was opened (one hash per wire turn).
    pub chain: Vec<u64>,
    /// AUDIO + transcription mode of the open setup: a socket cannot change it mid-reply.
    pub transcribe: bool,
    at: std::time::Instant,
}
impl Parked {
    pub fn new(session: Box<dyn LiveSession>, chain: Vec<u64>, transcribe: bool) -> Self { Self { session, chain, transcribe, at: std::time::Instant::now() } }
}

/// Sockets kept open between the model steps of one reply. One reply = one socket: the step that ends in a tool call
/// parks it, and the next step answers on it with `toolResponse` instead of reconnecting and replaying the history.
///
/// A parked socket is reused only when the incoming history is a strict extension of the history it was opened with.
/// Anything else - a different reply, a history the engine trimmed or compacted between steps, a turn that grew in place
/// - closes it, and the caller reconnects (the fallback in `client::attempt_live`). A socket reused against a history
/// that moved is how a reply goes silently wrong instead of just slow.
pub struct LiveSessions {
    map: std::sync::Mutex<std::collections::HashMap<String, Parked>>,
    ttl: std::time::Duration,
}
impl Default for LiveSessions {
    fn default() -> Self { Self::new(std::time::Duration::from_secs(600)) }
}
impl LiveSessions {
    /// `ttl` bounds how long a parked socket waits for its next step. Nothing is read from it while it waits, so a
    /// minutes-long tool keeps it parked; past the ttl it is closed and the next step reconnects.
    pub fn new(ttl: std::time::Duration) -> Self { Self { map: Default::default(), ttl } }
    /// The key of one reply: endpoint + model + the engine session it belongs to. `None` (no parking) when the caller has
    /// no session id: a key shared by two concurrent replies of one process could hand one reply's socket to the other.
    pub fn key(url: &str, model: &str, session: Option<&str>) -> Option<String> {
        let s = session.filter(|s| !s.is_empty())?;
        Some(format!("{url}\u{1}{model}\u{1}{s}"))
    }
    /// One hash per wire turn, so "the same history, then more" is a prefix compare.
    pub fn chain(turns: &[Value]) -> Vec<u64> {
        use std::hash::{Hash, Hasher};
        turns.iter().map(|t| { let mut h = std::collections::hash_map::DefaultHasher::new(); t.to_string().hash(&mut h); h.finish() }).collect()
    }
    /// True when `now` carries the parked history unchanged and then new turns.
    pub fn extends(parked: &[u64], now: &[u64]) -> bool { now.len() >= parked.len() && now[..parked.len()] == *parked }

    /// Take the socket parked for `key` when it can continue this history; otherwise close it and return `None`.
    pub fn take(&self, key: &str, now: &[u64]) -> Option<Parked> {
        let mut p = self.map.lock().unwrap_or_else(|e| e.into_inner()).remove(key)?;
        if p.at.elapsed() > self.ttl {
            log::info!("gemini live: parked session expired after {:?} without its next step; reconnecting", p.at.elapsed());
            p.session.close();
            return None;
        }
        if !Self::extends(&p.chain, now) {
            log::info!("gemini live: history moved between steps ({} parked turns, {} now); reconnecting with the full history", p.chain.len(), now.len());
            p.session.close();
            return None;
        }
        Some(p)
    }
    pub fn park(&self, key: String, p: Parked) {
        self.sweep();
        if let Some(old) = self.map.lock().unwrap_or_else(|e| e.into_inner()).insert(key, p) {
            let mut old = old;
            old.session.close();
        }
    }
    pub fn close(&self, key: &str) {
        if let Some(mut p) = self.map.lock().unwrap_or_else(|e| e.into_inner()).remove(key) { p.session.close(); }
    }
    /// Close every parked socket past its ttl (the reply was abandoned: cancel, error, or a step that never came).
    pub fn sweep(&self) {
        let mut g = self.map.lock().unwrap_or_else(|e| e.into_inner());
        let ttl = self.ttl;
        g.retain(|_, p| if p.at.elapsed() > ttl { p.session.close(); false } else { true });
    }
    pub fn len(&self) -> usize { self.map.lock().unwrap_or_else(|e| e.into_inner()).len() }
    pub fn is_empty(&self) -> bool { self.len() == 0 }
}
impl Drop for LiveSessions {
    fn drop(&mut self) {
        for (_, mut p) in self.map.lock().unwrap_or_else(|e| e.into_inner()).drain() { p.session.close(); }
    }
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

    /// Read frames until `on_frame` ends the step, leaving the socket open. `after_setup` is the content frame to send
    /// once the server answers `setupComplete` (fresh sockets only).
    fn pump(&self, s: &mut (dyn LiveSession + Send), after_setup: Option<&str>, cancel: &CancelToken, on_frame: &mut dyn FnMut(&str) -> Result<bool, crate::types::ModelError>, on_tick: &mut dyn FnMut() -> bool) -> Result<(), RunError> {
        let mut content = after_setup;
        let mut last = Instant::now();
        loop {
            let text = match s.read(cancel)? {
                Some(t) => t,
                None => {
                    if on_tick() { return Ok(()); }
                    if last.elapsed() > self.idle_timeout { return Err(io(format!("no data from Gemini Live for {}s", self.idle_timeout.as_secs()))); }
                    continue;
                }
            };
            last = Instant::now();
            if let Some(c) = content {
                if text.contains("\"setupComplete\"") { content = None; s.send(c)?; }
            }
            if on_frame(&text).map_err(RunError::Model)? { return Ok(()); }
        }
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

fn stream_shutdown(ws: &Ws) -> std::io::Result<()> { ws.get_ref().tcp().shutdown(std::net::Shutdown::Both) }

/// The socket `run_keep`/`resume` hand around between steps of one reply.
struct TcpSession { ws: Ws }
impl LiveSession for TcpSession {
    fn send(&mut self, frame: &str) -> Result<(), RunError> { self.ws.send(Message::Text(frame.to_string())).map_err(read_error) }
    fn read(&mut self, cancel: &CancelToken) -> Result<Option<String>, RunError> {
        if cancel.is_cancelled() { return Err(RunError::Live(LiveError::Cancelled)); }
        loop {
            match self.ws.read() {
                Ok(Message::Text(t)) => return Ok(Some(t)),
                // Gemini Live sends its JSON messages as binary frames.
                Ok(Message::Binary(b)) => return Ok(Some(String::from_utf8_lossy(&b).into_owned())),
                Ok(Message::Close(f)) => {
                    let (code, reason) = f.map(|f| (u16::from(f.code), f.reason.to_string())).unwrap_or((1005, String::new()));
                    return Err(RunError::Live(LiveError::Closed { code, reason }));
                }
                Ok(_) => continue,
                Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => return Ok(None),
                Err(e) => return Err(read_error(e)),
            }
        }
    }
    fn close(&mut self) {
        let _ = self.ws.close(None);
        let _ = self.ws.flush();
        let _ = stream_shutdown(&self.ws);
    }
}

impl TungsteniteTransport {
    fn open(&self, req: &LiveOpen, cancel: &CancelToken) -> Result<Box<dyn LiveSession>, RunError> {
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
        let mut s = TcpSession { ws };
        s.send(req.setup)?;
        Ok(Box::new(s))
    }
}

impl LiveTransport for TungsteniteTransport {
    fn supports_sessions(&self) -> bool { true }
    fn run(&self, req: &LiveRequest, cancel: &CancelToken, on_frame: &mut dyn FnMut(&str) -> Result<bool, crate::types::ModelError>, on_tick: &mut dyn FnMut() -> bool) -> Result<(), RunError> {
        let mut s = self.open(&LiveOpen { url: req.url, headers: req.headers, setup: req.setup }, cancel)?;
        let r = self.pump(&mut *s, Some(req.content), cancel, on_frame, on_tick);
        s.close();
        r
    }
    fn run_keep(&self, req: &LiveRequest, cancel: &CancelToken, on_frame: &mut dyn FnMut(&str) -> Result<bool, crate::types::ModelError>, on_tick: &mut dyn FnMut() -> bool) -> Result<Box<dyn LiveSession>, RunError> {
        let mut s = self.open(&LiveOpen { url: req.url, headers: req.headers, setup: req.setup }, cancel)?;
        match self.pump(&mut *s, Some(req.content), cancel, on_frame, on_tick) {
            Ok(()) => Ok(s),
            Err(e) => { s.close(); Err(e) }
        }
    }
    fn resume(&self, session: &mut (dyn LiveSession + Send), frame: &str, cancel: &CancelToken, on_frame: &mut dyn FnMut(&str) -> Result<bool, crate::types::ModelError>, on_tick: &mut dyn FnMut() -> bool) -> Result<(), RunError> {
        session.send(frame)?;
        self.pump(session, None, cancel, on_frame, on_tick)
    }
}
}
