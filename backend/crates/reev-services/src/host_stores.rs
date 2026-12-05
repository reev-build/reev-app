//! Concrete host-side implementations of the injected service traits, so hub assembly is a
//! one-liner per service. All persistence lives in reev-data / the encrypted credential store;
//! no secret value is ever logged or included in an error message.

use crate::credential::CredentialService;
use crate::error::{ServiceError, ServiceResult};
use crate::gen_ui::GenUiStateStore;
use crate::mcp_quota::{McpCredentialOutcome, OfficialMcpCredentialSource, OfficialMcpCredentialSnapshot, OfficialMcpPlanScope};
use crate::remote_projects::{RemoteCredentialStore, RemoteProjectMembershipStore, RemoteProjectsService};
use serde_json::{json, Value};
use std::sync::Arc;

// ---------- RemoteProjectMembershipStore over the SQLite remote-projects directory ----------

/// The hub's remote-projects directory (`RemoteProjectsService::open(db_path, controller)`)
/// already implements readDirectory/saveHost/bindHost over its SQLite store; this adapts the
/// RPC surface to the membership-flow trait.
impl RemoteProjectMembershipStore for RemoteProjectsService {
    fn read_directory(&self) -> ServiceResult<Value> {
        self.call("readDirectory", &[], &|| {})
    }
    fn save_host(&self, id: &str, target: &Value) -> ServiceResult<Value> {
        self.call("saveHost", &[json!({"id": id, "target": target})], &|| {})
    }
    fn bind_host(&self, id: &str, membership_id: &Value, resolved_id: &str, create_distinct_host: Option<bool>) -> ServiceResult<bool> {
        let mut input = json!({"id": id, "membershipId": membership_id, "resolvedId": resolved_id});
        if let Some(b) = create_distinct_host {
            input["createDistinctHost"] = Value::Bool(b);
        }
        Ok(!self.call("bindHost", &[input], &|| {})?.is_null())
    }
}

// ---------- RemoteCredentialStore over the encrypted credential store ----------

/// Remote-server connection tokens live in the same encrypted store as every other credential
/// (AES-GCM, atomic 0o600 writes). Secrets are only ever returned to the caller, never logged.
impl RemoteCredentialStore for CredentialService {
    fn load(&self, key: &str) -> ServiceResult<Option<String>> {
        CredentialService::load(self, key)
    }
    fn save(&self, key: &str, value: &str) -> ServiceResult<()> {
        CredentialService::save(self, key, value)
    }
}

// ---------- GenUiStateStore over the engine's own gen-ui state files ----------

/// Widget state where the engine already reads it: `<root>/<session_id>/<widget>.json`, each file
/// `{"path": <widget path>, "state": {"modelContent", "privateContent"}, "updatedAt": <ms>}`.
///
/// The engine's reader (`inproc.rs` `FileGenUiState` -> `GenUiStateProvider::entries`) reads `path`
/// and `state` out of every `*.json` in the session directory and ignores other keys, so the
/// channel and the engine share one file set: what `setState` writes is what the next turn's
/// `<untrusted_gen_ui_state>` block carries, and a file written by hand in that layout is what
/// `getState` answers. One writer, one reader, no second store and no sync between stores.
///
/// `scope_key` is `build_gen_ui_scope_key`'s JSON array `[workspace head, sessionId]`; only the
/// session id matters here and it is required to be a single path segment.
pub struct EngineGenUiStateStore {
    root: std::path::PathBuf,
}

impl EngineGenUiStateStore {
    /// `root` is `<data_dir>/gen-ui/state` — the directory `GenUiCfg.state` points the engine at.
    pub fn open(root: impl Into<std::path::PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn session_dir(&self, scope_key: &str) -> ServiceResult<std::path::PathBuf> {
        let v: Value = serde_json::from_str(scope_key).map_err(|_| ServiceError::Invalid("gen-ui scope key".into()))?;
        let session = v.get(1).and_then(Value::as_str).ok_or_else(|| ServiceError::Invalid("gen-ui scope key".into()))?;
        if session.is_empty()
            || session == "."
            || session == ".."
            || session.contains('/')
            || session.contains('\\')
            || session.contains('\0')
        {
            return Err(ServiceError::Invalid("gen-ui session id is not a path segment".into()));
        }
        Ok(self.root.join(session))
    }

    /// The file already holding `path`, whoever wrote it: the engine's reader takes the widget path
    /// from the file's content, so a file the app layer wrote by hand (`chart.json`) and one we wrote
    /// (`chart.html-1a2b3c4d5e.json`) are the same widget. Finding it first is what keeps one widget
    /// to one file — a second file for the same path would show up twice in the engine's walk.
    fn existing_file_for(&self, dir: &std::path::Path, path: &str) -> Option<std::path::PathBuf> {
        for entry in std::fs::read_dir(dir).ok()?.flatten() {
            let p = entry.path();
            if p.extension().and_then(|x| x.to_str()) != Some("json") {
                continue;
            }
            if record_from_file(&p).and_then(|r| r.get("path").and_then(Value::as_str).map(str::to_string)).as_deref() == Some(path) {
                return Some(p);
            }
        }
        None
    }

    fn file_for(&self, scope_key: &str, path: &str) -> ServiceResult<std::path::PathBuf> {
        let dir = self.session_dir(scope_key)?;
        Ok(self.existing_file_for(&dir, path).unwrap_or_else(|| dir.join(record_file_name(path))))
    }
}

/// `<stem>-<sha256(path)[..10]>.json`: one stable file per widget path. The name is ours alone —
/// the engine takes the widget path from the file's `path` field, so two files for one widget would
/// be the only way to end up with two records, and a hash of the full path rules that out.
fn record_file_name(path: &str) -> String {
    let stem: String = path
        .rsplit('/')
        .next()
        .unwrap_or(path)
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' { c.to_ascii_lowercase() } else { '-' })
        .take(60)
        .collect();
    let stem = stem.trim_matches('-');
    let stem = if stem.is_empty() { "widget" } else { stem };
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(path.as_bytes());
    let hex: String = digest.iter().take(5).map(|b| format!("{b:02x}")).collect();
    format!("{stem}-{hex}.json")
}

/// One record out of a state file, or `None` when the file is not one of ours.
fn record_from_file(path: &std::path::Path) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let widget_path = v.get("path").and_then(Value::as_str)?.to_string();
    let updated_at = v.get("updatedAt").and_then(Value::as_f64).unwrap_or_else(|| {
        std::fs::metadata(path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as f64)
            .unwrap_or(0.0)
    });
    Some(json!({"path": widget_path, "state": v.get("state").cloned().unwrap_or(Value::Null), "updatedAt": updated_at}))
}

impl GenUiStateStore for EngineGenUiStateStore {
    fn list_records(&self, scope_key: &str) -> ServiceResult<Vec<Value>> {
        let dir = self.session_dir(scope_key)?;
        let rd = match std::fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(ServiceError::Io(e)),
        };
        let mut out = vec![];
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().and_then(|x| x.to_str()) != Some("json") {
                continue;
            }
            // A file we cannot parse is left alone: it is not ours to delete and not a record.
            if let Some(rec) = record_from_file(&p) {
                out.push(rec);
            }
        }
        Ok(out)
    }

    fn read_record(&self, scope_key: &str, path: &str) -> ServiceResult<Option<Value>> {
        let file = self.file_for(scope_key, path)?;
        match record_from_file(&file) {
            // The hash makes a name collision between two paths impossible in practice; check anyway.
            Some(rec) if rec.get("path").and_then(Value::as_str) == Some(path) => Ok(Some(rec)),
            _ => Ok(None),
        }
    }

    fn write_record(&self, scope_key: &str, target: &Value, state: &Value, updated_at: f64) -> ServiceResult<()> {
        let path = target.get("path").and_then(Value::as_str).unwrap_or_default();
        let file = self.file_for(scope_key, path)?;
        let dir = file.parent().ok_or_else(|| ServiceError::Invalid("gen-ui state file has no parent".into()))?;
        std::fs::create_dir_all(dir)?;
        let body = json!({"path": path, "state": state, "updatedAt": updated_at});
        // Same-directory temp + rename: the engine's reader never sees a half-written file.
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("state.json").to_string();
        let tmp = dir.join(format!(".{name}.tmp"));
        std::fs::write(&tmp, serde_json::to_vec(&body)?)?;
        std::fs::rename(&tmp, &file)?;
        Ok(())
    }

    fn retain_records(&self, scope_key: &str, keep_paths: &[String]) -> ServiceResult<()> {
        let dir = self.session_dir(scope_key)?;
        let rd = match std::fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(ServiceError::Io(e)),
        };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().and_then(|x| x.to_str()) != Some("json") {
                continue;
            }
            let Some(rec) = record_from_file(&p) else { continue };
            let keep = rec.get("path").and_then(Value::as_str).map(|p| keep_paths.iter().any(|k| k == p)).unwrap_or(false);
            if !keep {
                std::fs::remove_file(&p)?;
            }
        }
        Ok(())
    }
}

// ---------- OfficialMcpCredentialSource over the credential store ----------

/// Resolves the official-MCP credential for the currently selected Coding Plan connection
/// (official-mcp/officialMcpCredentials.ts, credential-bearing core of
/// resolveOfficialMcpCredentials). The registry/plan-selection half is models-lane machinery;
/// the host supplies it as two closures (active provider family, plan scope for a family).
///
/// Fidelity to the TS anti-race rule: the JWT is read twice and any change between the reads
/// is reported as `official_auth_unavailable` rather than risking a spliced credential. The
/// token itself is never logged; only the failure reason string leaves this type.
pub struct OfficialMcpCredentialResolver {
    credentials: Arc<CredentialService>,
    active_provider_family: Box<dyn Fn() -> Option<String> + Send + Sync>,
    plan_scope: Box<dyn Fn(&str) -> Option<OfficialMcpPlanScope> + Send + Sync>,
}
impl OfficialMcpCredentialResolver {
    pub fn new(
        credentials: Arc<CredentialService>,
        active_provider_family: impl Fn() -> Option<String> + Send + Sync + 'static,
        plan_scope: impl Fn(&str) -> Option<OfficialMcpPlanScope> + Send + Sync + 'static,
    ) -> Self {
        Self {
            credentials,
            active_provider_family: Box::new(active_provider_family),
            plan_scope: Box::new(plan_scope),
        }
    }

    fn load_jwt(&self, family: &str) -> Result<Option<String>, String> {
        // maasJwtCredentialKey: oauth:{family}:access_token — per-family, never a cross-family
        // fallback (TS file header: a ZAI JWT against BigModel only yields a misleading 401).
        self.credentials
            .load(&format!("oauth:{family}:access_token"))
            .map(|v| v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()))
            .map_err(|e| e.to_string())
    }
}
impl OfficialMcpCredentialSource for OfficialMcpCredentialResolver {
    fn resolve(&self) -> Result<McpCredentialOutcome, String> {
        let unavailable = || McpCredentialOutcome::Unavailable { reason: "official_auth_unavailable".to_string() };
        let Some(family) = (self.active_provider_family)() else {
            return Ok(unavailable());
        };
        let Some(jwt) = self.load_jwt(&family)? else {
            // Incomplete login state (needs re-login), not "no plan".
            return Ok(unavailable());
        };
        // Two generations must never be spliced: re-read, and if the token rotated under us,
        // report unavailable rather than send a stale one.
        if self.load_jwt(&family)?.as_deref() != Some(jwt.as_str()) {
            return Ok(unavailable());
        }
        // buildOfficialMcpAuthHeaders (shared/official-mcp-auth.ts header names).
        let mut headers = vec![("Authorization".to_string(), format!("Bearer {jwt}"))];
        let scope = (self.plan_scope)(&family);
        match &scope {
            Some(OfficialMcpPlanScope::Team { organization_id, project_id }) => {
                headers.push(("Bigmodel-Target-Type".to_string(), "TEAM".to_string()));
                // Team identity is atomic: both ids or neither header.
                if let (Some(org), Some(proj)) = (organization_id, project_id) {
                    headers.push(("Bigmodel-Organization".to_string(), org.clone()));
                    headers.push(("Bigmodel-Project".to_string(), proj.clone()));
                }
            }
            Some(OfficialMcpPlanScope::Personal) => {
                headers.push(("Bigmodel-Target-Type".to_string(), "PERSONAL".to_string()));
            }
            None => {}
        }
        Ok(McpCredentialOutcome::Ok(OfficialMcpCredentialSnapshot {
            provider_family: family,
            plan_scope: scope,
            auth_headers: headers,
        }))
    }
}
