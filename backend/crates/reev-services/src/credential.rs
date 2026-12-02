//! Credential store: `credentials.json` = `{ key: "enc:v1:..." }`, whole-file read-modify-write under a
//! cross-process lock, atomic private write, corrupt file quarantined and never auto-overwritten.
use crate::cipher::Cipher;
use crate::fsutil::{atomic_write, backup_corrupt, with_file_lock};
use crate::{ServiceError, ServiceResult};
use std::collections::BTreeMap;
use std::path::PathBuf;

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
}
