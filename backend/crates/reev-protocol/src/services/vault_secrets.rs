//! Vault-backed `SecretResolver` for review_github (`get("github")`). The secret only ever flows
//! out of the encrypted credential store to the caller; it is never logged and never put on the wire.
use super::review_github::{set_secret_resolver, SecretResolver};
use reev_services::credential::CredentialService;
use reev_services::vault::VaultSecrets;
use std::sync::Arc;

pub struct VaultSecretResolver(pub VaultSecrets);

impl SecretResolver for VaultSecretResolver {
    fn get(&self, key: &str) -> Result<Option<String>, String> {
        self.0.get(key)
    }
}

/// Call once at hub startup with the same credential store the hub's `Services` uses.
pub fn install_vault_secret_resolver(creds: Arc<CredentialService>) {
    set_secret_resolver(Arc::new(VaultSecretResolver(VaultSecrets(creds))));
}

#[cfg(test)]
mod tests {
    use super::*;
    use reev_services::cipher::Cipher;

    #[test]
    fn resolves_vault_entries_and_misses_cleanly() {
        let d = tempfile::tempdir().unwrap();
        let creds = Arc::new(CredentialService::new(d.path().join("c.json"), Cipher::from_secret("k")));
        let r = VaultSecretResolver(VaultSecrets(creds.clone()));
        assert_eq!(r.get("github").unwrap(), None);
        VaultSecrets(creds.clone()).set("github", "ghp_x").unwrap();
        assert_eq!(r.get("github").unwrap().as_deref(), Some("ghp_x"));
        assert_eq!(r.get("  ").unwrap(), None);
        // the resolver is the only path: nothing leaks through Debug-free errors
        assert_eq!(r.get("other").unwrap(), None);
    }

    #[test]
    fn undecryptable_store_is_unavailable_not_a_token() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("c.json");
        let creds = Arc::new(CredentialService::new(p.clone(), Cipher::from_secret("k")));
        VaultSecrets(creds).set("github", "ghp_x").unwrap();
        let other = Arc::new(CredentialService::new(p, Cipher::from_secret("different")));
        let r = VaultSecretResolver(VaultSecrets(other));
        assert_eq!(r.get("github").unwrap_err(), "vault unavailable");
    }
}
