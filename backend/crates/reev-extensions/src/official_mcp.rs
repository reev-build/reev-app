//! Port of `official-mcp/officialMcpCredentials.ts` and `officialMcpIssuanceAudit.ts`.
//! Credentials never cross RPC: this module only builds request headers in-process. The host supplies the
//! credential store reads through `CredentialSource`; tokens are redacted from `Debug` and never logged.
use base64::Engine;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};

pub const H_AUTHORIZATION: &str = "Authorization";
pub const H_CODING_PLAN: &str = "X-Bigmodel-Authorization";
pub const H_TARGET_TYPE: &str = "Bigmodel-Target-Type";
pub const H_ORGANIZATION: &str = "Bigmodel-Organization";
pub const H_PROJECT: &str = "Bigmodel-Project";

pub const RESERVED_HEADERS: &[&str] = &["authorization", "x-bigmodel-authorization", "bigmodel-target-type", "bigmodel-organization", "bigmodel-project", "x-coding-plan-api-key", "mcp-session-id", "mcp-protocol-version"];
pub fn is_reserved_header(name: &str) -> bool { RESERVED_HEADERS.contains(&name.trim().to_ascii_lowercase().as_str()) }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family { Zai, Bigmodel }
impl Family {
    pub fn as_str(self) -> &'static str { match self { Family::Zai => "zai", Family::Bigmodel => "bigmodel" } }
    /// Credential-store key of the MaaS login JWT (`oauth:<provider>:access_token`).
    pub fn maas_jwt_key(self) -> &'static str { match self { Family::Zai => "oauth:zai:access_token", Family::Bigmodel => "oauth:bigmodel:access_token" } }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope { Personal, Team { organization_id: String, project_id: String } }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure { Unavailable, PlanRequired }
impl Failure { pub fn reason(self) -> &'static str { match self { Failure::Unavailable => "official_auth_unavailable", Failure::PlanRequired => "official_auth_plan_required" } } }

#[derive(Clone, PartialEq)]
pub struct Snapshot { pub jwt: String, pub coding_plan_authorization: Option<String>, pub family: Family, pub plan_scope: Option<Scope>, pub wire_scope: Option<Scope> }
impl std::fmt::Debug for Snapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Snapshot").field("family", &self.family).field("plan_scope", &self.plan_scope).field("wire_scope", &self.wire_scope).finish_non_exhaustive()
    }
}

/// One read of everything selection depends on. Two reads must agree or the resolver retries (original: 2 attempts).
#[derive(Clone, PartialEq)]
pub struct Inputs {
    pub jwt: String,
    pub active_provider: Option<Family>,
    /// Selected coding-plan connection; `None` = none selected (identity-only outcome).
    pub selected: Option<Selected>,
    pub maas_jwt: Option<String>,
}
#[derive(Clone, PartialEq)]
pub struct Selected { pub family: Family, pub provider_exists: bool, pub plan_scope: Option<Scope>, pub wire_scope: Option<Scope> }

pub trait CredentialSource { fn read(&self) -> Result<Inputs, Failure>; }

pub fn resolve(src: &dyn CredentialSource) -> Result<Snapshot, Failure> {
    for attempt in 0..2 {
        let a = match src.read() { Ok(a) => a, Err(e) => { if attempt == 0 { continue } return Err(e) } };
        let Some(sel) = a.selected.clone() else {
            // no coding plan selected: identity-only (JWT, no plan headers)
            match src.read() { Ok(b) if b == a => return Ok(Snapshot { jwt: a.jwt, coding_plan_authorization: None, family: a.active_provider.unwrap_or(Family::Zai), plan_scope: None, wire_scope: None }), _ => continue }
        };
        if a.active_provider != Some(sel.family) { return Err(Failure::Unavailable) }
        let maas = a.maas_jwt.as_deref().map(str::trim).unwrap_or("");
        if maas.is_empty() { return Err(Failure::Unavailable) }
        match src.read() { Ok(b) if b == a => {}, _ => continue }
        if !sel.provider_exists { return Err(Failure::PlanRequired) }
        return Ok(Snapshot { jwt: a.jwt, coding_plan_authorization: Some(maas.to_string()), family: sel.family, plan_scope: sel.plan_scope, wire_scope: sel.wire_scope });
    }
    Err(Failure::Unavailable)
}

/// Identity headers for one request. Team identity is atomic: both organization and project, or neither.
pub fn build_headers(s: &Snapshot) -> Vec<(String, String)> {
    let mut h = vec![(H_AUTHORIZATION.to_string(), format!("Bearer {}", s.jwt))];
    if let Some(c) = s.coding_plan_authorization.as_deref().filter(|c| !c.is_empty()) { h.push((H_CODING_PLAN.into(), format!("Bearer {c}"))); }
    match &s.wire_scope {
        Some(Scope::Personal) => h.push((H_TARGET_TYPE.into(), "PERSONAL".into())),
        Some(Scope::Team { organization_id, project_id }) if !organization_id.is_empty() && !project_id.is_empty() => {
            h.push((H_TARGET_TYPE.into(), "TEAM".into()));
            h.push((H_ORGANIZATION.into(), organization_id.clone()));
            h.push((H_PROJECT.into(), project_id.clone()));
        }
        _ => {}
    }
    h
}

/// Remaining JWT lifetime in seconds, for diagnostics only. Never used for control flow.
pub fn jwt_expires_in_seconds(token: &str, now_secs: f64) -> Option<i64> {
    let payload = token.split('.').nth(1)?;
    let b = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?;
    let v: Value = serde_json::from_slice(&b).ok()?;
    let exp = v.get("exp")?.as_f64().filter(|e| e.is_finite())?;
    Some((exp - now_secs).round() as i64)
}

/// Log dedupe key, bucketed by an hour of remaining lifetime.
pub fn credential_resolved_log_key(family: Family, plan_target: Option<&str>, expires_in: Option<i64>) -> String {
    let bucket = expires_in.map(|e| (e.div_euclid(3600)).to_string()).unwrap_or_else(|| "?".into());
    format!("{}|{}|{}", family.as_str(), plan_target.unwrap_or("-"), bucket)
}

/// Bounded first-issuance audit: `mark_first` is true the first time a (plugin, mcp, workspace) triple is seen.
pub struct IssuanceAudit { cap: usize, order: VecDeque<String>, seen: HashMap<String, ()> }
impl IssuanceAudit {
    pub fn new(max_entries: usize) -> Self { IssuanceAudit { cap: max_entries.max(1), order: VecDeque::new(), seen: HashMap::new() } }
    pub fn mark_first(&mut self, plugin_id: &str, mcp_key: &str, workspace_key: &str) -> bool {
        let k = format!("{plugin_id}\0{mcp_key}\0{workspace_key}");
        if self.seen.contains_key(&k) { return false }
        self.seen.insert(k.clone(), ());
        self.order.push_back(k);
        while self.order.len() > self.cap { if let Some(o) = self.order.pop_front() { self.seen.remove(&o); } }
        true
    }
}
impl Default for IssuanceAudit { fn default() -> Self { Self::new(256) } }
