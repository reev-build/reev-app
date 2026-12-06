//! One vault (`reev_services::vault::VaultSecrets`, the encrypted credential store) behind every
//! `SecretResolver` trait in the workspace. Values are never logged; errors name only the reference.
use reev_services::vault::VaultSecrets;

#[derive(Clone)]
pub struct HubVault(pub VaultSecrets);

impl reev_protocol::services::review_github::SecretResolver for HubVault {
    fn get(&self, key: &str) -> Result<Option<String>, String> {
        self.0.get(key)
    }
}
/// MCP remote headers: `${vault:NAME}`. A missing secret is an error, never a literal placeholder.
impl reev_agent_tools::mcp_remote::SecretResolver for HubVault {
    fn resolve(&self, name: &str) -> Result<String, String> {
        self.0.get(name)?.ok_or_else(|| format!("secret `{name}` is not in the vault"))
    }
}
/// Provider registry `secret_ref` names.
impl reev_agent_auth::registry::SecretResolver for HubVault {
    fn secret(&self, name: &str) -> Option<String> {
        self.0.get(name).ok().flatten()
    }
}

/// Registers the vault with the review_github hook; returns it for the MCP manager / provider registry.
impl reev_agent_tools::mcp_oauth_flow::TokenStore for HubVault {
    fn get(&self, key: &str) -> Result<Option<String>, String> { self.0.get(key) }
    fn set(&self, key: &str, value: &str) -> Result<(), String> { self.0.set(key, value) }
    fn delete(&self, key: &str) -> Result<(), String> { self.0.delete(key) }
}

/// The vault installed by `install`, for lanes that assemble outside the registry build
/// (e.g. the Android engine's tool registry) but must share the one credential path.
static INSTALLED: std::sync::OnceLock<HubVault> = std::sync::OnceLock::new();

/// The installed vault, once any registry build has run. None before that.
pub fn installed() -> Option<HubVault> {
    INSTALLED.get().cloned()
}

pub fn install(credentials: std::sync::Arc<reev_services::credential::CredentialService>) -> HubVault {
    let v = HubVault(VaultSecrets(credentials));
    reev_protocol::services::review_github::set_secret_resolver(std::sync::Arc::new(v.clone()));
    let _ = INSTALLED.set(v.clone());
    v
}

/// Connects the effective user MCP servers with `${vault:NAME}` references resolved through the vault.
/// A missing secret skips that server (reason names only the reference); other servers still connect.
/// Pin gating stays with the caller (`McpManager::tools_pinned`).
pub fn build_mcp_manager(home: &std::path::Path, cwd: Option<&std::path::Path>, vault: &HubVault) -> reev_agent_tools::mcp_client::McpManager {
    // The session's workspace counts: a server declared in the project must reach the model, not only
    // the ones in the user's own config.
    let records = reev_extensions::mcp::effective_servers(home, cwd);
    // The resolver is kept, not just used once: `mcp/session/connect` opens a server after start, and
    // `${vault:NAME}` in that server's config can only be resolved by the vault the manager holds.
    reev_agent_tools::mcp_client::McpManager::from_records_shared(&records, cwd, std::sync::Arc::new(vault.clone()), None)
        // The config root as well, so a server added in settings while the session runs can be connected
        // without a restart: `connect_named` re-reads the effective servers from here before resolving a name.
        .with_home(home)
}

#[cfg(test)]
mod tests {
    use super::*;
    use reev_services::{cipher::Cipher, credential::CredentialService};
    use std::sync::Arc;

    #[test]
    fn one_vault_serves_all_resolvers() {
        let d = tempfile::tempdir().unwrap();
        let cs = Arc::new(CredentialService::new(d.path().join("c.json"), Cipher::from_secret("k")));
        let v = install(cs);
        v.0.set("github", "tok").unwrap();
        assert_eq!(reev_agent_tools::mcp_remote::SecretResolver::resolve(&v, "github").unwrap(), "tok");
        assert!(reev_agent_tools::mcp_remote::SecretResolver::resolve(&v, "nope").unwrap_err().contains("nope"));
        assert_eq!(reev_agent_auth::registry::SecretResolver::secret(&v, "github").as_deref(), Some("tok"));
        assert_eq!(reev_agent_auth::registry::SecretResolver::secret(&v, "nope"), None);
        assert_eq!(reev_protocol::services::review_github::SecretResolver::get(&v, "github").unwrap().as_deref(), Some("tok"));
    }
}
