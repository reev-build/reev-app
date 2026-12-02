//! Direct-TLS front for the loopback hub (opt-in remote mode). Never plain HTTP off loopback: this
//! listener terminates TLS 1.2/1.3 (rustls+ring, the cert from `tls_cert`) and pipes each connection to the
//! hub on 127.0.0.1. The hub keeps seeing a loopback peer, so per-peer auth rate limits apply to the
//! tunnel as a whole here; use Tailscale/Cloudflare modes if per-client limiting is needed.
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

pub fn server_config(cert_der: Vec<u8>, key_pkcs8: Vec<u8>) -> Result<Arc<rustls::ServerConfig>, String> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let cfg = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_no_client_auth()
        .with_single_cert(vec![CertificateDer::from(cert_der)], PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key_pkcs8)))
        .map_err(|e| e.to_string())?;
    Ok(Arc::new(cfg))
}

/// Listen on `bind` (e.g. 0.0.0.0:8443) and forward decrypted bytes to `upstream` (the loopback hub).
/// Returns the bound address. Threads run for the life of the process.
pub fn serve(bind: SocketAddr, upstream: SocketAddr, cfg: Arc<rustls::ServerConfig>) -> std::io::Result<SocketAddr> {
    let l = TcpListener::bind(bind)?;
    let addr = l.local_addr()?;
    std::thread::spawn(move || {
        for tcp in l.incoming().flatten() {
            let cfg = cfg.clone();
            std::thread::spawn(move || {
                let _ = pipe(tcp, upstream, cfg);
            });
        }
    });
    Ok(addr)
}

fn pipe(tcp: TcpStream, upstream: SocketAddr, cfg: Arc<rustls::ServerConfig>) -> std::io::Result<()> {
    tcp.set_nodelay(true).ok();
    let up = TcpStream::connect_timeout(&upstream, Duration::from_secs(3))?;
    up.set_nodelay(true).ok();
    let conn = rustls::ServerConnection::new(cfg).map_err(|e| std::io::Error::other(e.to_string()))?;
    // handshake with a deadline so a stalled client cannot pin a thread
    tcp.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut tls = rustls::StreamOwned::new(conn, tcp);
    while tls.conn.is_handshaking() {
        tls.conn.complete_io(&mut tls.sock)?;
    }
    tls.sock.set_read_timeout(Some(Duration::from_millis(20)))?;
    up.set_read_timeout(Some(Duration::from_millis(20)))?;
    let mut up_r = up.try_clone()?;
    let mut up_w = up;
    let mut buf = vec![0u8; 16 * 1024];
    loop {
        let mut idle = true;
        match tls.read(&mut buf) {
            Ok(0) => return Ok(()),
            Ok(n) => { up_w.write_all(&buf[..n])?; idle = false; }
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => return Ok(()),
        }
        match up_r.read(&mut buf) {
            Ok(0) => { let _ = tls.conn.send_close_notify(); let _ = tls.flush(); return Ok(()); }
            Ok(n) => { tls.write_all(&buf[..n])?; tls.flush()?; idle = false; }
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => return Ok(()),
        }
        if idle { std::thread::sleep(Duration::from_millis(2)); }
    }
}

/// One call for the hub bootstrap: issue/load the cert in `dir`, publish its pin on the pairing store
/// (so `createCode` carries it) and start the TLS front. `names` go into the cert SAN.
pub fn start_direct_tls(dir: &std::path::Path, names: &[String], bind: SocketAddr, upstream: SocketAddr, devices: &crate::device_auth::DeviceAuthStore) -> Result<SocketAddr, String> {
    let c = crate::tls_cert::load_or_create(dir, names).map_err(|e| e.to_string())?;
    devices.set_pin(Some(c.pin_hex()));
    let cfg = server_config(c.cert_der, c.key_pkcs8)?;
    serve(bind, upstream, cfg).map_err(|e| e.to_string())
}
