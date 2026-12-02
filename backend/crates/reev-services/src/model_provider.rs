//! model-provider chunk: credential key/store/service, settings invalidation filter, the API-key
//! resolver's pure parts, the provisioning credential allowlist reader, the off-peak selection
//! view and the settings connectivity adapter.
//!
//! providerRuntime.ts, providerProvisioningTarget.ts and zcodeBuiltinRemoteConfig.ts are
//! deferred to the models lane (they assemble the @zcode/provider registry/facade crates
//! and provider-node's downloadZCodeBuiltinRelease); see
//! docs/model-provider-models-lane-spec.md for the exact contract.

use crate::credential::CredentialService;
use crate::{ServiceError, ServiceResult};
use serde_json::{json, Map, Value};

// ---------- accountProviderCredentialKey.ts ----------

/// Team scopes key by product/org/project; personal scopes by plan kind and provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountProviderCredentialScope {
    StartPlan { provider_id: String, account_identity: String },
    IndividualCodingPlan { provider_id: String, account_identity: String },
    TeamCodingPlan { provider_id: String, account_identity: String, product_id: String, organization_id: String, project_id: String },
}

fn required(value: &str, label: &str) -> Result<String, String> {
    let normalized = value.trim();
    if normalized.is_empty() {
        return Err(format!("Account Provider 缺少{label}"));
    }
    Ok(normalized.to_string())
}

fn encode_component(s: &str) -> String {
    s.bytes().map(|c| if c.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&c) { (c as char).to_string() } else { format!("%{c:02X}") }).collect()
}

/// The private physical credential-store key; account identity stays inside the services
/// credential boundary instead of spreading into provider/protocol/UI keys.
pub fn account_provider_credential_key(scope: &AccountProviderCredentialScope) -> Result<String, String> {
    let (provider_id, account_identity, scope_part) = match scope {
        AccountProviderCredentialScope::StartPlan { provider_id, account_identity } => (
            required(provider_id, "Provider ID")?,
            required(account_identity, "账号身份")?,
            format!("start-plan:{}", encode_component(&required(provider_id, "Provider ID")?)),
        ),
        AccountProviderCredentialScope::IndividualCodingPlan { provider_id, account_identity } => (
            required(provider_id, "Provider ID")?,
            required(account_identity, "账号身份")?,
            format!("coding-plan:{}", encode_component(&required(provider_id, "Provider ID")?)),
        ),
        AccountProviderCredentialScope::TeamCodingPlan { provider_id, account_identity, product_id, organization_id, project_id } => (
            required(provider_id, "Provider ID")?,
            required(account_identity, "账号身份")?,
            [
                "team".to_string(),
                encode_component(&required(provider_id, "Provider ID")?),
                encode_component(&required(product_id, "Team Product ID")?),
                encode_component(&required(organization_id, "Team Organization ID")?),
                encode_component(&required(project_id, "Team Project ID")?),
            ]
            .join(":"),
        ),
    };
    let _ = provider_id;
    Ok(format!("account-provider:{scope_part}:account:{}:api-key", encode_component(&account_identity)))
}

// ---------- accountProviderCredentialStore.ts ----------

/// Request-scoped Account Provider credentials over the encrypted store; the legacy provider
/// store is never a credential source. Saving an empty key deletes.
pub struct AccountProviderCredentialStore {
    credentials: std::sync::Arc<CredentialService>,
}

fn require_credential_key(value: &str) -> ServiceResult<String> {
    let normalized = value.trim();
    if normalized.is_empty() {
        return Err(ServiceError::Invalid("Account Provider Credential Key 不能为空".into()));
    }
    Ok(normalized.to_string())
}

fn normalize_api_key(value: Option<String>) -> Option<String> {
    value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

impl AccountProviderCredentialStore {
    pub fn new(credentials: std::sync::Arc<CredentialService>) -> Self {
        Self { credentials }
    }
    pub fn load_api_key(&self, credential_key: &str) -> ServiceResult<Option<String>> {
        let key = require_credential_key(credential_key)?;
        Ok(normalize_api_key(self.credentials.load(&key)?))
    }
    pub fn save_api_key(&self, credential_key: &str, api_key: &str) -> ServiceResult<()> {
        let key = require_credential_key(credential_key)?;
        match normalize_api_key(Some(api_key.to_string())) {
            Some(normalized) => self.credentials.save(&key, &normalized),
            None => self.credentials.delete(&key),
        }
    }
    pub fn delete_api_key(&self, credential_key: &str) -> ServiceResult<()> {
        self.credentials.delete(&require_credential_key(credential_key)?)
    }
}

// ---------- accountProviderInvalidation.ts ----------

pub const ACCOUNT_PROVIDER_SETTING_KEYS: [&str; 3] = [
    "providerFamilyDomain",
    "providerFamilyConnectionSelections",
    "zcodeEndpointOrigin",
];

/// The refresh reason for a settings update, or None when no account-connection key changed.
pub fn account_provider_invalidation_reason(updated_keys: &[&str]) -> Option<String> {
    let hits: Vec<&str> = updated_keys.iter().filter(|k| ACCOUNT_PROVIDER_SETTING_KEYS.contains(k)).copied().collect();
    if hits.is_empty() { None } else { Some(format!("settings:{}", hits.join(","))) }
}

// ---------- accountProviderApiTypes.ts ----------

pub const DEFAULT_ORG_NAME: &str = "默认机构";
pub const DEFAULT_PROJECT_NAME: &str = "默认项目";

// ---------- accountProviderApiKeyResolver.ts (pure parts) ----------

/// `pickOrgAndProject`: personal API keys resolve only from non-team projects (projectType != 2),
/// preferring the default-named org/project.
pub fn pick_org_and_project(customer_info: &Value) -> Option<(String, String)> {
    let organizations = customer_info.get("organizations").and_then(Value::as_array)?;
    let personal: Vec<(&Value, Vec<&Value>)> = organizations
        .iter()
        .map(|org| {
            let projects: Vec<&Value> = org
                .get("projects")
                .and_then(Value::as_array)
                .map(|p| {
                    p.iter()
                        .filter(|project| {
                    // Matches TS `String(project.projectType ?? "").trim() !== "2"`.
                    let rendered = match project.get("projectType") {
                        Some(Value::String(s)) => s.clone(),
                        Some(other) => other.to_string(),
                        None => String::new(),
                    };
                    rendered.trim() != "2"
                })
                        .collect()
                })
                .unwrap_or_default();
            (org, projects)
        })
        .filter(|(org, projects)| org.get("organizationId").and_then(Value::as_str).is_some() && !projects.is_empty())
        .collect();
    if personal.is_empty() {
        return None;
    }
    let selected = personal
        .iter()
        .find(|(org, _)| org.get("organizationName").and_then(Value::as_str).unwrap_or("").contains(DEFAULT_ORG_NAME))
        .unwrap_or(&personal[0]);
    let org_id = selected.0.get("organizationId").and_then(Value::as_str)?;
    let project = selected
        .1
        .iter()
        .find(|p| p.get("projectName").and_then(Value::as_str).unwrap_or("").contains(DEFAULT_PROJECT_NAME))
        .copied()
        .unwrap_or(selected.1[0]);
    let project_id = project.get("projectId").and_then(Value::as_str)?;
    Some((org_id.to_string(), project_id.to_string()))
}

// ---------- providerProvisioningSource.ts (credential allowlist) ----------

pub const PROVIDER_PROVISIONING_OAUTH_CREDENTIAL_KEYS: [&str; 8] = [
    "oauth:active_provider",
    "oauth:zai:access_token",
    "oauth:zai:refresh_token",
    "oauth:zai:user_info",
    "oauth:bigmodel:access_token",
    "oauth:bigmodel:refresh_token",
    "oauth:bigmodel:user_info",
    "zcodejwttoken",
];

fn read_credential_file_raw(path: &std::path::Path) -> ServiceResult<Option<Map<String, Value>>> {
    let raw = match std::fs::read_to_string(path) {
        Ok(r) => r,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let parsed: Value = serde_json::from_str(&raw)?;
    match parsed.as_object() {
        Some(m) => Ok(Some(m.clone())),
        None => Err(ServiceError::Corrupt("Credential Store 必须是 JSON 对象".into())),
    }
}

/// `readProvisioningCredentials`: decrypt only allowlisted oauth-session entries; corrupt values
/// outside the allowlist never block a sync, empty values are skipped.
pub fn read_provisioning_credentials(path: &std::path::Path, cipher: &crate::cipher::Cipher) -> ServiceResult<Vec<(String, String)>> {
    let Some(parsed) = read_credential_file_raw(path)? else { return Ok(vec![]) };
    let mut entries = Vec::new();
    for (key, encrypted) in &parsed {
        if !PROVIDER_PROVISIONING_OAUTH_CREDENTIAL_KEYS.contains(&key.as_str()) {
            continue;
        }
        let Some(encrypted) = encrypted.as_str() else {
            return Err(ServiceError::Corrupt(format!("Credential allowlist value must be a string: {key}")));
        };
        let value = cipher.decrypt(encrypted)?;
        if value.trim().is_empty() {
            continue;
        }
        entries.push((key.clone(), value));
    }
    Ok(entries)
}

/// `listProviderProvisioningCredentialKeys`: the target's replace-allowlist deletion semantics.
pub fn list_provider_provisioning_credential_keys(path: &std::path::Path) -> ServiceResult<Vec<String>> {
    let Some(parsed) = read_credential_file_raw(path)? else { return Ok(vec![]) };
    Ok(parsed.keys().filter(|k| PROVIDER_PROVISIONING_OAUTH_CREDENTIAL_KEYS.contains(&k.as_str())).cloned().collect())
}

pub fn resolve_credential_file_path(app_config_dir: &std::path::Path) -> std::path::PathBuf {
    app_config_dir.join("credentials.json")
}

// ---------- offPeakModelSelectionView.ts ----------

pub const OFF_PEAK_PROVIDER_ID_ZAI: &str = "account:zai-offpeak-idle-plan";
pub const OFF_PEAK_PROVIDER_ID_BIGMODEL: &str = "account:bigmodel-offpeak-idle-plan";

/// `projectModelSelectionProviderView`: keep the registry fields the selection view exposes.
fn project_provider_view(provider: &Value) -> Value {
    let models: Vec<Value> = provider
        .get("models")
        .and_then(Value::as_array)
        .map(|ms| ms.iter().map(|m| json!({ "modelId": m.get("modelId").cloned().unwrap_or(Value::Null), "config": m.get("config").cloned().unwrap_or(Value::Null) })).collect())
        .unwrap_or_default();
    json!({
        "providerId": provider.get("providerId").cloned().unwrap_or(Value::Null),
        "providerName": provider.get("providerName").cloned().unwrap_or(Value::Null),
        "templateId": provider.get("templateId").cloned().unwrap_or(Value::Null),
        "config": provider.get("config").cloned().unwrap_or(Value::Null),
        "models": models,
    })
}

/// Off-Peak projects only its fixed hidden providers, never other hidden candidates.
pub fn build_off_peak_model_selection_view(registry: &Value) -> Value {
    let providers: Vec<Value> = registry
        .get("providers")
        .and_then(Value::as_array)
        .map(|ps| {
            ps.iter()
                .filter(|p| {
                    let id = p.get("providerId").and_then(Value::as_str).unwrap_or("");
                    (id == OFF_PEAK_PROVIDER_ID_ZAI || id == OFF_PEAK_PROVIDER_ID_BIGMODEL)
                        && p.get("config").and_then(|c| c.get("visibility")).and_then(Value::as_str) == Some("hidden")
                })
                .map(project_provider_view)
                .collect()
        })
        .unwrap_or_default();
    json!({ "revision": registry.get("revision").cloned().unwrap_or(Value::Null), "providers": providers })
}

// ---------- providerSettingsConnectivity.ts ----------

/// The settings page hands a persisted ModelSelection to the formal model execution chain; auth,
/// headers, reasoning mapping and streaming stay there. The adapter only normalizes the outcome.
pub fn test_provider_settings_connectivity(
    executor: &dyn Fn(&str, Option<&str>, &str, &str) -> Result<(), String>,
    workspace_path: &str,
    workspace_identity: Option<&str>,
    provider_id: &str,
    model_id: &str,
) -> Value {
    match executor(workspace_path, workspace_identity, provider_id, model_id) {
        Ok(()) => json!({ "success": true }),
        Err(message) => json!({ "success": false, "error": { "message": message } }),
    }
}

// ---------- model-provider/accountProviderApiClient.ts ----------

/// `isSuccessfulRemoteCode`: missing code is success; accepted markers are number 0/200 and
/// string "0"/"200". Anything else (including null after a present key) is failure.
pub fn is_successful_remote_code(payload: &Value) -> bool {
    match payload.get("code") {
        None | Some(Value::Null) => true,
        Some(Value::Number(n)) => n.as_f64() == Some(0.0) || n.as_f64() == Some(200.0),
        Some(Value::String(s)) => s == "0" || s == "200",
        _ => false,
    }
}

/// `fetchRemoteData`: GET `url` through `read_api_json`; returns `data` (None when null/absent)
/// unless the envelope's code marks failure (`remote request failed: <message>`; message may be
/// missing) or transport fails (`remote request error: <error>`).
pub fn fetch_remote_data(
    client: &dyn crate::oauth_providers::HttpClient,
    url: &str,
    timeout_ms: u64,
) -> Result<Option<Value>, String> {
    let payload = crate::providers_api::read_api_json(client, url, "GET", vec![], None, timeout_ms)
        .map_err(|e| format!("remote request error: {e}"))?;
    if !is_successful_remote_code(&payload) {
        let message = payload
            .get("message")
            .and_then(Value::as_str)
            .map(str::to_string);
        return Err(match message {
            Some(m) => format!("remote request failed: {m}"),
            None => "remote request failed".to_string(),
        });
    }
    Ok(payload.get("data").filter(|d| !d.is_null()).cloned())
}
