//! Vault lookups over the encrypted credential store. Secrets live under `vault:<name>`;
//! the same lookup serves the review_github `SecretResolver` (`get("github")`) and the MCP `${vault:NAME}`
//! header placeholder resolver (hub glue implements each crate's trait by calling `VaultSecrets::get`).
use crate::credential::CredentialService;
use crate::ServiceError;
use std::sync::Arc;

#[derive(Clone)]
pub struct VaultSecrets(pub Arc<CredentialService>);

pub fn vault_key(name: &str) -> String {
    format!("vault:{name}")
}

impl VaultSecrets {
    /// `Ok(None)` = not stored; `Err` = store unavailable (corrupt/undecryptable). The secret is never logged.
    pub fn get(&self, name: &str) -> Result<Option<String>, String> {
        if name.trim().is_empty() {
            return Ok(None);
        }
        match self.0.load(&vault_key(name)) {
            Ok(v) => Ok(v.filter(|s| !s.is_empty())),
            Err(ServiceError::Invalid(_)) => Ok(None),
            Err(_) => Err("vault unavailable".into()),
        }
    }
    pub fn set(&self, name: &str, value: &str) -> Result<(), String> {
        self.0.save(&vault_key(name), value).map_err(|_| "vault unavailable".to_string())
    }
    pub fn delete(&self, name: &str) -> Result<(), String> {
        self.0.delete(&vault_key(name)).map_err(|_| "vault unavailable".to_string())
    }
}
