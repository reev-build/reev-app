//! Credential store: `credentials.json` = `{ key: "enc:v1:..." }`, whole-file read-modify-write under a
//! cross-process lock, atomic private write, corrupt file quarantined and never auto-overwritten.
use crate::cipher::Cipher;
use crate::fsutil::{atomic_write, backup_corrupt, with_file_lock};
use crate::{ServiceError, ServiceResult};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Sentinel key: `__keycheck = "ok"`, written the first time this build opens a usable store and
/// re-read at every boot. It proves the store decrypts with the current cipher, which is the cheap way
/// to catch a store whose ciphertext came from another device (a restored backup, or a device whose
/// Keystore key is gone) before the user meets it as a chain of per-provider sign-outs.
pub const KEYCHECK: &str = "__keycheck";

/// What the boot check found. `Lost` carries why, for the log and the one-shot marker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyCheck {
    Ok,
    Lost(String),
}

pub struct CredentialService {
    file: PathBuf,
    cipher: Cipher,
}

impl CredentialService {
    pub fn new(file: PathBuf, cipher: Cipher) -> Self {
        Self { file, cipher }
    }
    fn key(k: &str) -> ServiceResult<&str> {
        if k.trim().is_empty() {
            return Err(ServiceError::Invalid("credential key must be non-empty".into()));
        }
        Ok(k)
    }
    fn read_all(&self) -> ServiceResult<BTreeMap<String, String>> {
        let raw = match std::fs::read_to_string(&self.file) {
            Ok(r) => r,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Default::default()),
            Err(e) => return Err(e.into()),
        };
        match serde_json::from_str::<BTreeMap<String, String>>(&raw) {
            Ok(m) => Ok(m),
            Err(_) => {
                let b = backup_corrupt(&self.file);
                Err(ServiceError::Corrupt(format!(
                    "credentials are corrupt: {} (backup: {})",
                    self.file.display(),
                    b.map(|p| p.display().to_string()).unwrap_or_default()
                )))
            }
        }
    }
    fn write_all(&self, m: &BTreeMap<String, String>) -> ServiceResult<()> {
        let mut s = serde_json::to_string_pretty(m)?;
        s.push('\n');
        atomic_write(&self.file, s.as_bytes(), true)
    }
    pub fn load(&self, key: &str) -> ServiceResult<Option<String>> {
        let k = Self::key(key)?;
        match self.read_all()?.get(k) {
            None => Ok(None),
            Some(v) => self.cipher.decrypt(v).map(Some),
        }
    }
    pub fn save(&self, key: &str, value: &str) -> ServiceResult<()> {
        let k = Self::key(key)?;
        let enc = self.cipher.encrypt(value);
        with_file_lock(&self.file, || {
            let mut m = self.read_all()?;
            m.insert(k.to_string(), enc);
            self.write_all(&m)
        })
    }
    pub fn delete(&self, key: &str) -> ServiceResult<()> {
        let k = Self::key(key)?;
        with_file_lock(&self.file, || {
            let mut m = self.read_all()?;
            m.remove(k);
            self.write_all(&m)
        })
    }
    /// Derived-cache recovery: if the stored value cannot be decrypted, delete it and return None.
    pub fn recover_unreadable(&self, key: &str) -> ServiceResult<Option<String>> {
        let k = Self::key(key)?;
        with_file_lock(&self.file, || {
            let mut m = self.read_all()?;
            let Some(raw) = m.get(k).cloned() else { return Ok(None) };
            match self.cipher.decrypt(&raw) {
                Ok(v) => Ok(Some(v)),
                Err(ServiceError::Decrypt(_)) => {
                    m.remove(k);
                    self.write_all(&m)?;
                    Ok(None)
                }
                Err(e) => Err(e),
            }
        })
    }
    /// Prove the store decrypts with this boot's cipher, installing the sentinel when it is missing.
    ///
    /// Probe order: the sentinel if it is there, else any stored entry. A store written before this
    /// check existed still proves its key by decrypting one of its own values, so the upgrade does not
    /// report a loss that never happened.
    ///
    /// A store that cannot be decrypted is reported once and then marked with the current key, so the
    /// user is told once at launch rather than at every boot; the entries the old key wrote stay
    /// unreadable until each is replaced by a fresh save.
    pub fn check_key(&self) -> KeyCheck {
        let entries = match self.read_all() {
            Ok(m) => m,
            // Corrupt JSON, not a lost key: read_all already moved the file aside, so the next boot
            // starts from an empty store and writes a sentinel that matches the current key.
            Err(e) => return KeyCheck::Lost(e.to_string()),
        };
        let probe = entries
            .get(KEYCHECK)
            .or_else(|| entries.values().next())
            .cloned();
        let Some(raw) = probe else {
            // Nothing stored: nothing to lose. Record the sentinel for the next boot.
            let _ = self.save(KEYCHECK, "ok");
            return KeyCheck::Ok;
        };
        match self.cipher.decrypt(&raw) {
            Ok(_) => {
                if !entries.contains_key(KEYCHECK) {
                    let _ = self.save(KEYCHECK, "ok");
                }
                KeyCheck::Ok
            }
            Err(e) => {
                let _ = self.save(KEYCHECK, "ok");
                KeyCheck::Lost(e.to_string())
            }
        }
    }
}
