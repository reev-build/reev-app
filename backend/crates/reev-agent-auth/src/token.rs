use crate::error::{AuthError, Result};
use crate::util::unix_now;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct AccountInfo {
    pub email: Option<String>,
    pub subject: Option<String>,
    /// ChatGPT workspace/account id (sent as `chatgpt-account-id` on the legacy Codex backend).
    pub account_id: Option<String>,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TokenSet {
    /// Stable key of the provider: "chatgpt", "chatgpt-codex", "github-copilot", ...
    pub provider: String,
    /// Issued OAuth client id (ChatGPT dynamic registration: bound to one account/workspace).
    pub client_id: Option<String>,
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub id_token: Option<String>,
    /// Unix seconds. 0 = never expires (e.g. GitHub OAuth tokens).
    pub expires_at: u64,
    pub scopes: Vec<String>,
    pub account: AccountInfo,
    /// Provider-specific extras (e.g. host id, api endpoint, Qwen resource_url).
    pub extra: BTreeMap<String, String>,
}

impl fmt::Debug for TokenSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TokenSet")
            .field("provider", &self.provider)
            .field("client_id", &self.client_id)
            .field("access_token", &"<redacted>")
            .field("refresh_token", &self.refresh_token.as_ref().map(|_| "<redacted>"))
            .field("expires_at", &self.expires_at)
            .field("scopes", &self.scopes)
            .field("account_email", &self.account.email)
            .finish()
    }
}

impl TokenSet {
    pub fn is_expired(&self, skew_secs: u64) -> bool {
        self.expires_at != 0 && unix_now() + skew_secs >= self.expires_at
    }
    pub fn has_scope(&self, s: &str) -> bool {
        self.scopes.iter().any(|x| x == s)
    }
}

/// Where tokens live. In REEV this should be backed by the hub's secret store (the user's own server).
pub trait TokenStore: Send + Sync {
    fn load(&self, key: &str) -> Result<Option<TokenSet>>;
    fn save(&self, key: &str, t: &TokenSet) -> Result<()>;
    fn delete(&self, key: &str) -> Result<()>;
    fn list(&self) -> Result<Vec<String>>;
}

#[derive(Default)]
pub struct MemoryTokenStore(Mutex<BTreeMap<String, TokenSet>>);

impl TokenStore for MemoryTokenStore {
    fn load(&self, key: &str) -> Result<Option<TokenSet>> {
        Ok(self.0.lock().unwrap().get(key).cloned())
    }
    fn save(&self, key: &str, t: &TokenSet) -> Result<()> {
        self.0.lock().unwrap().insert(key.to_string(), t.clone());
        Ok(())
    }
    fn delete(&self, key: &str) -> Result<()> {
        self.0.lock().unwrap().remove(key);
        Ok(())
    }
    fn list(&self) -> Result<Vec<String>> {
        Ok(self.0.lock().unwrap().keys().cloned().collect())
    }
}

/// One JSON file per key, written atomically (tmp + rename) with owner-only permissions (0600, dir 0700).
pub struct FileTokenStore {
    dir: PathBuf,
}

impl FileTokenStore {
    pub fn new(dir: impl Into<PathBuf>) -> Result<Self> {
        let dir = dir.into();
        std::fs::create_dir_all(&dir).map_err(|e| AuthError::Storage(e.to_string()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
        }
        Ok(FileTokenStore { dir })
    }
    fn path(&self, key: &str) -> Result<PathBuf> {
        if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.') || key.starts_with('.') {
            return Err(AuthError::Storage("invalid key".into()));
        }
        Ok(self.dir.join(format!("{key}.json")))
    }
}

impl TokenStore for FileTokenStore {
    fn load(&self, key: &str) -> Result<Option<TokenSet>> {
        let p = self.path(key)?;
        match std::fs::read_to_string(&p) {
            Ok(s) => serde_json::from_str(&s).map(Some).map_err(|e| AuthError::Storage(e.to_string())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(AuthError::Storage(e.to_string())),
        }
    }
    fn save(&self, key: &str, t: &TokenSet) -> Result<()> {
        use std::io::Write;
        let p = self.path(key)?;
        let tmp = p.with_extension("json.tmp");
        let data = serde_json::to_vec_pretty(t).map_err(|e| AuthError::Storage(e.to_string()))?;
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp).map_err(|e| AuthError::Storage(e.to_string()))?;
        f.write_all(&data).and_then(|_| f.sync_all()).map_err(|e| AuthError::Storage(e.to_string()))?;
        std::fs::rename(&tmp, &p).map_err(|e| AuthError::Storage(e.to_string()))
    }
    fn delete(&self, key: &str) -> Result<()> {
        match std::fs::remove_file(self.path(key)?) {
            Ok(_) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(AuthError::Storage(e.to_string())),
        }
    }
    fn list(&self) -> Result<Vec<String>> {
        let mut v = vec![];
        for e in std::fs::read_dir(&self.dir).map_err(|e| AuthError::Storage(e.to_string()))? {
            let n = e.map_err(|e| AuthError::Storage(e.to_string()))?.file_name().to_string_lossy().to_string();
            if let Some(k) = n.strip_suffix(".json") {
                v.push(k.to_string());
            }
        }
        v.sort();
        Ok(v)
    }
}
