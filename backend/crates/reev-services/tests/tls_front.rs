use reev_services::{tls_cert, tls_front};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{ring as rring, verify_tls12_signature, verify_tls13_signature, CryptoProvider};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;

#[derive(Debug)]
struct Pin { pin: String, prov: Arc<CryptoProvider> }
impl ServerCertVerifier for Pin {
    fn verify_server_cert(&self, cert: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, rustls::Error> {
        // locate the SPKI inside the cert: the device would parse it; here find the ecPublicKey SPKI prefix
        let d = cert.as_ref();
        let marker = [0x30u8, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x02, 0x01];
        let at = d.windows(marker.len()).position(|w| w == marker).ok_or(rustls::Error::General("no spki".into()))?;
        let h: String = Sha256::digest(&d[at..at + 91]).iter().map(|b| format!("{b:02x}")).collect();
        if h == self.pin { Ok(ServerCertVerified::assertion()) } else { Err(rustls::Error::General("pin mismatch".into())) }
    }
    fn verify_tls12_signature(&self, m: &[u8], c: &CertificateDer<'_>, s: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(m, c, s, &self.prov.signature_verification_algorithms)
    }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer<'_>, s: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(m, c, s, &self.prov.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> { self.prov.signature_verification_algorithms.supported_schemes() }
}

fn client(pin: &str, addr: std::net::SocketAddr) -> std::io::Result<String> {
    let prov = Arc::new(rring::default_provider());
    let cfg = rustls::ClientConfig::builder_with_provider(prov.clone())
        .with_safe_default_protocol_versions().unwrap()
        .dangerous().with_custom_certificate_verifier(Arc::new(Pin { pin: pin.into(), prov })).with_no_client_auth();
    let conn = rustls::ClientConnection::new(Arc::new(cfg), ServerName::try_from("hub.local").unwrap()).unwrap();
    let mut t = rustls::StreamOwned::new(conn, TcpStream::connect(addr)?);
    t.write_all(b"ping")?;
    let mut out = [0u8; 4];
    t.read_exact(&mut out)?;
    Ok(String::from_utf8_lossy(&out).into())
}

#[test]
fn pinned_tls_roundtrip_and_wrong_pin_refused() {
    let dir = tempfile::tempdir().unwrap();
    let names = vec!["hub.local".to_string(), "192.168.1.5".to_string()];
    let c = tls_cert::load_or_create(dir.path(), &names).unwrap();
    // stable pin across reload; key file is private
    assert_eq!(tls_cert::load_or_create(dir.path(), &names).unwrap().pin_hex(), c.pin_hex());
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; assert_eq!(std::fs::metadata(dir.path().join("hub-tls.key.pk8")).unwrap().permissions().mode() & 0o777, 0o600); }
    // echo upstream standing in for the loopback hub
    let up = TcpListener::bind("127.0.0.1:0").unwrap();
    let up_addr = up.local_addr().unwrap();
    std::thread::spawn(move || { for mut s in up.incoming().flatten() { let mut b = [0u8; 4]; if s.read_exact(&mut b).is_ok() { let _ = s.write_all(&b); } } });
    let cfg = tls_front::server_config(c.cert_der.clone(), c.key_pkcs8.clone()).unwrap();
    let addr = tls_front::serve("127.0.0.1:0".parse().unwrap(), up_addr, cfg).unwrap();
    assert_eq!(client(&c.pin_hex(), addr).unwrap(), "ping");
    assert!(client(&"00".repeat(32), addr).is_err(), "wrong pin must fail");
    // plain TCP/HTTP is not served in the clear
    let mut raw = TcpStream::connect(addr).unwrap();
    raw.write_all(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    raw.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
    let mut o = Vec::new();
    let _ = raw.read_to_end(&mut o);
    assert!(!String::from_utf8_lossy(&o).contains("HTTP/1.1 200"));
}
