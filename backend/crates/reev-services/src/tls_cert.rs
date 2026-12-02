//! Self-signed hub certificate for the opt-in direct-TLS remote mode, plus its pin.
//! No rcgen/openssl: the X.509 DER is built by hand and signed with ring (ECDSA P-256 / SHA-256).
//! The device pins `sha256(SubjectPublicKeyInfo DER)` (carried in the pairing QR payload), so the cert
//! needs no CA and the pin survives re-issue as long as the key is kept. Key + cert live in `dir`
//! (`hub-tls.key.pk8` 0600, `hub-tls.cert.der`); a missing/expired cert is re-issued with the SAME key.
use crate::fsutil::atomic_write;
use crate::{ServiceError, ServiceResult};
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_ASN1_SIGNING};
use sha2::{Digest, Sha256};
use std::net::IpAddr;
use std::path::Path;

pub struct HubCert {
    pub cert_der: Vec<u8>,
    pub key_pkcs8: Vec<u8>,
    pub spki_der: Vec<u8>,
}
impl HubCert {
    /// Lowercase hex sha256 of the SPKI DER: what the pairing payload carries as `sha256:<hex>`.
    pub fn pin_hex(&self) -> String { Sha256::digest(&self.spki_der).iter().map(|b| format!("{b:02x}")).collect() }
}

const VALID_DAYS: i64 = 5 * 365;
const OID_ECDSA_SHA256: &[u8] = &[0x06, 0x08, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x04, 0x03, 0x02];

fn der(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut o = vec![tag];
    match body.len() {
        n if n < 128 => o.push(n as u8),
        n if n < 256 => o.extend([0x81, n as u8]),
        n => o.extend([0x82, (n >> 8) as u8, n as u8]),
    }
    o.extend_from_slice(body);
    o
}
fn cat(parts: &[&[u8]]) -> Vec<u8> { parts.concat() }

/// (year, month, day) from days since 1970-01-01 (Howard Hinnant's civil_from_days).
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}
fn utc_time(secs: i64) -> Vec<u8> {
    let (y, m, d) = civil(secs.div_euclid(86_400));
    let r = secs.rem_euclid(86_400);
    // UTCTime covers 1950..2049 only
    der(0x17, format!("{:02}{:02}{:02}{:02}{:02}{:02}Z", y % 100, m, d, r / 3600, r % 3600 / 60, r % 60).as_bytes())
}

fn spki_of(pubkey: &[u8]) -> Vec<u8> {
    let alg = der(0x30, &cat(&[&[0x06, 0x07, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x02, 0x01], &[0x06, 0x08, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x03, 0x01, 0x07]]));
    der(0x30, &cat(&[&alg, &der(0x03, &cat(&[&[0], pubkey]))]))
}

/// Build + sign a certificate for `names` (DNS names or IP literals) valid from `now_secs`.
pub fn build_cert(pkcs8: &[u8], names: &[String], now_secs: i64) -> ServiceResult<HubCert> {
    let rng = SystemRandom::new();
    let kp = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8, &rng).map_err(|_| ServiceError::Corrupt("tls key".into()))?;
    let spki = spki_of(kp.public_key().as_ref());
    let mut serial = [0u8; 16];
    rng.fill(&mut serial).map_err(|_| ServiceError::Corrupt("rng".into()))?;
    serial[0] &= 0x7f; // positive
    serial[0] |= 0x40; // no leading zero byte
    let name = der(0x30, &der(0x31, &der(0x30, &cat(&[&[0x06, 0x03, 0x55, 0x04, 0x03], &der(0x0C, b"REEV Hub")]))));
    let alg = der(0x30, OID_ECDSA_SHA256);
    let validity = der(0x30, &cat(&[&utc_time(now_secs - 3600), &utc_time(now_secs + VALID_DAYS * 86_400)]));
    let mut san = Vec::new();
    for n in names {
        match n.parse::<IpAddr>() {
            Ok(IpAddr::V4(v)) => san.extend(der(0x87, &v.octets())),
            Ok(IpAddr::V6(v)) => san.extend(der(0x87, &v.octets())),
            Err(_) => san.extend(der(0x82, n.as_bytes())),
        }
    }
    let ext_san = der(0x30, &cat(&[&[0x06, 0x03, 0x55, 0x1D, 0x11], &der(0x04, &der(0x30, &san))]));
    let ext_bc = der(0x30, &cat(&[&[0x06, 0x03, 0x55, 0x1D, 0x13], &der(0x04, &der(0x30, &[]))]));
    let exts = der(0xA3, &der(0x30, &cat(&[&ext_bc, &ext_san])));
    let tbs = der(0x30, &cat(&[&[0xA0, 0x03, 0x02, 0x01, 0x02], &der(0x02, &serial), &alg, &name, &validity, &name, &spki, &exts]));
    let sig = kp.sign(&rng, &tbs).map_err(|_| ServiceError::Corrupt("tls sign".into()))?;
    let cert = der(0x30, &cat(&[&tbs, &alg, &der(0x03, &cat(&[&[0], sig.as_ref()]))]));
    Ok(HubCert { cert_der: cert, key_pkcs8: pkcs8.to_vec(), spki_der: spki })
}

fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Load the persisted key (or create one) and return a cert for `names` that is valid now. The cert is
/// re-issued when the SAN set changed or it is within 30 days of expiry, always with the same key (stable pin).
pub fn load_or_create(dir: &Path, names: &[String]) -> ServiceResult<HubCert> {
    std::fs::create_dir_all(dir)?;
    let (kf, cf, nf) = (dir.join("hub-tls.key.pk8"), dir.join("hub-tls.cert.der"), dir.join("hub-tls.names"));
    let now = now_secs();
    let key = match std::fs::read(&kf) {
        Ok(k) if EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &k, &SystemRandom::new()).is_ok() => k,
        _ => {
            let k = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &SystemRandom::new()).map_err(|_| ServiceError::Corrupt("rng".into()))?;
            atomic_write(&kf, k.as_ref(), true)?;
            k.as_ref().to_vec()
        }
    };
    let want = names.join("\n");
    let issued = std::fs::metadata(&cf).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64);
    let fresh = issued.is_some_and(|t| now - t < (VALID_DAYS - 30) * 86_400) && std::fs::read_to_string(&nf).ok().as_deref() == Some(want.as_str());
    let built = build_cert(&key, names, now)?;
    if fresh {
        if let Ok(old) = std::fs::read(&cf) {
            return Ok(HubCert { cert_der: old, ..built });
        }
    }
    atomic_write(&cf, &built.cert_der, false)?;
    atomic_write(&nf, want.as_bytes(), false)?;
    Ok(built)
}
