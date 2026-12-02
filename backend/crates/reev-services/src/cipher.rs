//! `enc:v1:` AES-256-GCM, byte-compatible with the original credentialCipherProvider.
//! key = sha256(secret); value = `enc:v1:` + b64url(iv12) + "." + b64url(tag16) + "." + b64url(ct).
use crate::{ServiceError, ServiceResult};
use aes_gcm::aead::generic_array::GenericArray;
use aes_gcm::aead::{AeadInPlace, KeyInit};
use aes_gcm::aes::Aes256;
use aes_gcm::{AesGcm, Nonce};
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use base64::Engine;
use rand::RngCore;
use sha2::{Digest, Sha256};

const PREFIX: &str = "enc:v1:";
type Gcm = AesGcm<Aes256, aes_gcm::aes::cipher::consts::U12>;

pub struct Cipher {
    key: [u8; 32],
}

fn node_platform() -> &'static str {
    if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "macos") {
        "darwin"
    } else if cfg!(target_os = "windows") {
        "win32"
    } else {
        "linux"
    }
}

impl Cipher {
    pub fn from_secret(secret: &str) -> Self {
        Self { key: Sha256::digest(secret.as_bytes()).into() }
    }
    /// ZCODE_CREDENTIAL_SECRET, else the original fallback `zcode-credential-fallback:{platform}:{home}:{user}`.
    pub fn from_env() -> Self {
        if let Ok(s) = std::env::var("ZCODE_CREDENTIAL_SECRET") {
            if !s.is_empty() {
                return Self::from_secret(&s);
            }
        }
        let user = std::env::var("USER")
            .or_else(|_| std::env::var("LOGNAME"))
            .or_else(|_| std::env::var("USERNAME"))
            .unwrap_or_else(|_| "unknown".into());
        let home = crate::paths::home_dir();
        Self::from_secret(&format!(
            "zcode-credential-fallback:{}:{}:{}",
            node_platform(),
            home.display(),
            user
        ))
    }
    pub fn encrypt(&self, value: &str) -> String {
        let mut iv = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut iv);
        let c = Gcm::new(GenericArray::from_slice(&self.key));
        let mut buf = value.as_bytes().to_vec();
        let tag = c
            .encrypt_in_place_detached(Nonce::from_slice(&iv), b"", &mut buf)
            .expect("gcm encrypt");
        format!("{PREFIX}{}.{}.{}", B64.encode(iv), B64.encode(tag), B64.encode(buf))
    }
    /// Values without the prefix are returned as-is (legacy plaintext), like the original.
    pub fn decrypt(&self, value: &str) -> ServiceResult<String> {
        let Some(payload) = value.strip_prefix(PREFIX) else {
            return Ok(value.to_string());
        };
        let bad = |m: &str| ServiceError::Decrypt(m.to_string());
        let parts: Vec<&str> = payload.split('.').collect();
        if parts.len() != 3 || parts[0].is_empty() || parts[1].is_empty() {
            return Err(bad("invalid ciphertext format"));
        }
        let iv = B64.decode(parts[0]).map_err(|_| bad("invalid ciphertext format"))?;
        let tag = B64.decode(parts[1]).map_err(|_| bad("invalid ciphertext format"))?;
        let mut ct = B64.decode(parts[2]).map_err(|_| bad("invalid ciphertext format"))?;
        if iv.len() != 12 {
            return Err(bad("invalid IV length"));
        }
        if tag.len() != 16 {
            return Err(bad("invalid auth tag length"));
        }
        let c = Gcm::new(GenericArray::from_slice(&self.key));
        c.decrypt_in_place_detached(Nonce::from_slice(&iv), b"", &mut ct, GenericArray::from_slice(&tag))
            .map_err(|_| bad("key mismatch or corrupted ciphertext"))?;
        String::from_utf8(ct).map_err(|_| bad("key mismatch or corrupted ciphertext"))
    }
}
