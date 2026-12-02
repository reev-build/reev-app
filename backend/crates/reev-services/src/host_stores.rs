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

fn db_err(e: reev_data::error::DataError) -> ServiceError {
    ServiceError::Db(e.to_string())
}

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

// ---------- GenUiStateStore over reev-data ----------

/// `GenUiStateStore` backed by `reev_data::gen_ui::GenUiStore` (one SQLite row per
/// (scope key, widget path)). Wire: `services.enable_gen_ui(Arc::new(ReevDataGenUiStore::open(path)?))`.
pub struct ReevDataGenUiStore {
    inner: reev_data::gen_ui::GenUiStore,
}
impl ReevDataGenUiStore {
    pub fn open(path: &std::path::Path) -> Result<Self, reev_data::error::DataError> {
        Ok(Self { inner: reev_data::gen_ui::GenUiStore::open(path)? })
    }
}
impl GenUiStateStore for ReevDataGenUiStore {
    fn list_records(&self, scope_key: &str) -> ServiceResult<Vec<Value>> {
        self.inner.list_records(scope_key).map_err(db_err)
    }
    fn read_record(&self, scope_key: &str, path: &str) -> ServiceResult<Option<Value>> {
        self.inner.read_record(scope_key, path).map_err(db_err)
    }
    fn write_record(&self, scope_key: &str, target: &Value, state: &Value, updated_at: f64) -> ServiceResult<()> {
        self.inner.write_record(scope_key, target, state, updated_at).map_err(db_err)
    }
    fn retain_records(&self, scope_key: &str, keep_paths: &[String]) -> ServiceResult<()> {
        self.inner.retain_records(scope_key, keep_paths).map_err(db_err)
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
