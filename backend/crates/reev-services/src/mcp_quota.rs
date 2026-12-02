//! Port of usage-stats/providers/zcodeMcpQuotaProvider.ts: the ZCode official server-MCP usage
//! quota read (`GET /api/v1/mcp/usage`).
//!
//! Auth is NOT implemented here: the identity headers must be the same 5 headers the server MCP
//! endpoint uses, whose only producer is official-mcp's buildOfficialMcpAuthHeaders. This module
//! receives an injected `OfficialMcpCredentialSource` that returns the resolved credential
//! snapshot together with the ready headers; it never builds, extends, or re-prefixes headers.
//!
//! Deviation: the TS module logs request/response lines (header names only, truncated body);
//! the hub has no service logger yet, so the log calls are dropped. The failure semantics
//! (every failure returns None) are unchanged.

use crate::oauth_providers::HttpClient;
use crate::{ServiceError, ServiceResult};
use serde_json::{json, Value};
use std::collections::HashMap;

const MCP_USAGE_PATH: &str = "/api/v1/mcp/usage";
const REQUEST_TIMEOUT_MS: u64 = 15_000;
/// `MCP_USAGE_QUOTA_LIMIT_TYPE`.
pub const MCP_USAGE_QUOTA_LIMIT_TYPE: &str = "MCP_USAGE_LIMIT";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpQuotaTargetType {
    Personal,
    Team,
}

/// The credential snapshot's attribution scope (from official-mcp's planScope).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpQuotaScope {
    pub provider_family: String,
    pub target_type: McpQuotaTargetType,
    pub organization_id: Option<String>,
    pub project_id: Option<String>,
}

/// The attribution of the entitlement query this MCP quota read belongs to.
#[derive(Debug, Clone)]
pub struct McpQuotaRequestScope {
    pub provider_family: String,
    pub organization_id: Option<String>,
    pub project_id: Option<String>,
}

/// `matchesMcpQuotaScope`: credentials come from the currently selected connection while
/// entitlements are queried per provider tab; without this check one tab would show the other
/// plan's MCP quota.
pub fn matches_mcp_quota_scope(scope: &McpQuotaScope, request: &McpQuotaRequestScope) -> bool {
    if scope.provider_family != request.provider_family {
        return false;
    }
    fn trim(v: &Option<String>) -> &str {
        v.as_deref().map(str::trim).unwrap_or("")
    }
    let req_org = trim(&request.organization_id);
    let req_proj = trim(&request.project_id);
    let request_is_team = !req_org.is_empty() && !req_proj.is_empty();
    if !request_is_team {
        return scope.target_type == McpQuotaTargetType::Personal;
    }
    if scope.target_type != McpQuotaTargetType::Team {
        return false;
    }
    trim(&scope.organization_id) == req_org && trim(&scope.project_id) == req_proj
}

/// `buildMcpQuotaAggregateLimit`: the server-aggregated total mapped to one UsageQuotaLimit so
/// the existing quota bar/card rendering is reused. `percentage` keeps the quota API semantics
/// (share USED); the display side inverts it. None when there is no usable limit (no 0% bar).
pub fn build_mcp_quota_aggregate_limit(total_usage: &Value, next_reset_time_ms: Option<f64>) -> Option<Value> {
    let limit = total_usage.get("limit").and_then(Value::as_f64)?.max(0.0);
    if limit <= 0.0 {
        return None;
    }
    // remaining is already floored at 0 server-side; clamp the upper bound too so corrupt data
    // (remaining > limit) can't push the displayed remainder past 100%.
    let remaining = total_usage.get("remaining").and_then(Value::as_f64)?.max(0.0).min(limit);
    let used = total_usage.get("used").and_then(Value::as_f64)?.max(0.0);
    let used_percentage = (100.0 - (remaining / limit) * 100.0).max(0.0).min(100.0);
    let mut out = json!({
        "type": MCP_USAGE_QUOTA_LIMIT_TYPE,
        "currentValue": used,
        "usage": used,
        "remaining": remaining,
        "percentage": used_percentage,
        // usageDetails stays empty: StatusCards renders it as a model name, which doesn't fit.
        "usageDetails": [],
    });
    if let Some(t) = next_reset_time_ms {
        out.as_object_mut().unwrap().insert("nextResetTime".into(), json!(t));
    }
    Some(out)
}

/// The official-MCP credential snapshot as resolved by the official-mcp lane: attribution
/// (family + plan scope) plus the ready-made auth headers from buildOfficialMcpAuthHeaders.
#[derive(Debug, Clone)]
pub struct OfficialMcpCredentialSnapshot {
    pub provider_family: String,
    pub plan_scope: Option<OfficialMcpPlanScope>,
    pub auth_headers: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OfficialMcpPlanScope {
    Team { organization_id: Option<String>, project_id: Option<String> },
    Personal,
}

/// `OfficialMcpCredentialOutcome`.
#[derive(Debug, Clone)]
pub enum McpCredentialOutcome {
    Ok(OfficialMcpCredentialSnapshot),
    /// official_auth_plan_required / official_auth_unavailable: no request is sent.
    Unavailable { reason: String },
}

/// Injected official-MCP credential source (credential resolution, not header building).
pub trait OfficialMcpCredentialSource: Send + Sync {
    fn resolve(&self) -> Result<McpCredentialOutcome, String>;
}

fn read_scope_from_credential_snapshot(snapshot: &OfficialMcpCredentialSnapshot) -> Option<McpQuotaScope> {
    match snapshot.plan_scope.as_ref()? {
        OfficialMcpPlanScope::Team { organization_id, project_id } => Some(McpQuotaScope {
            provider_family: snapshot.provider_family.clone(),
            target_type: McpQuotaTargetType::Team,
            organization_id: organization_id.clone(),
            project_id: project_id.clone(),
        }),
        OfficialMcpPlanScope::Personal => Some(McpQuotaScope {
            provider_family: snapshot.provider_family.clone(),
            target_type: McpQuotaTargetType::Personal,
            organization_id: None,
            project_id: None,
        }),
    }
}

/// `UsageMcpQuotaSnapshot`.
#[derive(Debug, Clone)]
pub struct McpQuotaSnapshot {
    pub aggregate: Value,
    pub level: Option<String>,
    pub scope: McpQuotaScope,
    pub server_time_ms: f64,
}

fn finite(obj: &Value, key: &str) -> Option<f64> {
    obj.get(key).and_then(Value::as_f64).filter(|f| f.is_finite())
}

/// `fetchMcpQuotaSnapshot`: optional data plane — every failure returns None and never affects
/// the entitlement snapshot itself. Only a URL-build failure (env misconfiguration) is an Err,
/// matching the TS function throwing before its try/catch.
pub fn fetch_mcp_quota_snapshot(
    client: &dyn HttpClient,
    credential_source: &dyn OfficialMcpCredentialSource,
    env: &HashMap<String, String>,
    request_scope: &McpQuotaRequestScope,
) -> ServiceResult<Option<McpQuotaSnapshot>> {
    let outcome = match credential_source.resolve() {
        Ok(o) => o,
        Err(_) => return Ok(None),
    };
    let snapshot = match outcome {
        McpCredentialOutcome::Ok(s) => s,
        McpCredentialOutcome::Unavailable { .. } => return Ok(None),
    };
    let Some(scope) = read_scope_from_credential_snapshot(&snapshot) else {
        return Ok(None);
    };
    if !matches_mcp_quota_scope(&scope, request_scope) {
        return Ok(None);
    }
    let url = crate::providers_api::build_runtime_zcode_api_url(env, MCP_USAGE_PATH)
        .map_err(ServiceError::Network)?;
    // read_api_json covers the TS failure branches uniformly: non-2xx, transport error, and
    // JSON parse failure all degrade to None.
    let payload = match crate::providers_api::read_api_json(
        client,
        &url,
        "GET",
        snapshot.auth_headers.clone(),
        None,
        REQUEST_TIMEOUT_MS,
    ) {
        Ok(p) => p,
        Err(_) => return Ok(None),
    };
    // mcpUsageEnvelopeSchema: code required number; data optional/nullable.
    let Some(obj) = payload.as_object() else { return Ok(None) };
    let Some(code) = obj.get("code").and_then(Value::as_f64) else { return Ok(None) };
    if code != 0.0 {
        return Ok(None);
    }
    let Some(data) = obj.get("data").filter(|d| d.is_object()) else { return Ok(None) };
    let Some(server_time) = finite(data, "server_time") else { return Ok(None) };
    if let Some(next) = data.get("next_refresh_at") {
        if !next.is_null() && next.as_f64().filter(|f| f.is_finite()).is_none() {
            return Ok(None);
        }
    }
    if let Some(level) = data.get("level") {
        if !level.is_null() && !level.is_string() {
            return Ok(None);
        }
    }
    // total_usage is deliberately optional: a missing field gets its own branch (the incident
    // behind this comment was the server renaming buckets -> total_usage and the quota bar
    // vanishing silently).
    let Some(total_usage) = data.get("total_usage").filter(|t| t.is_object()) else {
        return Ok(None);
    };
    if finite(total_usage, "used").is_none() || finite(total_usage, "limit").is_none() || finite(total_usage, "remaining").is_none() {
        return Ok(None);
    }
    let next_reset_time_ms = finite(data, "next_refresh_at").map(|t| t * 1000.0);
    let Some(aggregate) = build_mcp_quota_aggregate_limit(total_usage, next_reset_time_ms) else {
        return Ok(None);
    };
    Ok(Some(McpQuotaSnapshot {
        aggregate,
        level: data.get("level").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string),
        scope,
        server_time_ms: server_time * 1000.0,
    }))
}
