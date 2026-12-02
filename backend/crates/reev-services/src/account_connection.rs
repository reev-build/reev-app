//! Account provider connection resolution. Ports
//! model-provider/accountProviderConnectionResolver.ts.
//!
//! NOT ported here:
//! - `createAccountProviderConfigSource`: assembles @zcode/provider's AccountProviderService
//!   and config source (provider registry) — belongs to the models lane, see
//!   docs/model-provider-models-lane-spec.md.
//! - `resolveCurrentAccountAccess`: already ported as
//!   project_token::resolve_current_account_access.
//!
//! Sync port: `Promise.all` fan-out (per-provider API-key loads, identity re-checks)
//! runs sequentially; results are identical because the original awaited every branch
//! before publishing.

use crate::account_auth::Family;
use crate::coding_plan_availability::{Availability, AvailabilityProvider, PlanKind, UnavailableReason};
use crate::{ServiceError, ServiceResult};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Mutex;

/// `AccountProviderConnectionSettings`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConnectionSettings {
    pub provider_family_domain: Option<Family>,
    /// `ProviderFamilyConnectionSelectionSettings` as JSON.
    pub selections: Value,
    /// Legacy connections whose identity the host cannot prove yet (runtime fact only).
    pub unresolved_families: Vec<Family>,
}

/// `AccountProviderConnectionResult`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConnectionResult {
    pub provider_id: String,
    /// available | pending | unavailable | unknown
    pub status: &'static str,
    /// Account-domain unavailable reason (not-authenticated | not-connected |
    /// credential-failed | not-entitled); only on unavailable entries.
    pub unavailable_reason: Option<&'static str>,
    /// Only set on non-derived entries (start/individual/team).
    pub current: Option<bool>,
    /// Only set on non-derived entries.
    pub connection_key: Option<String>,
    pub models: Option<Vec<String>>,
    pub effective_at: Option<f64>,
    pub reset_previous: bool,
    pub entitlement_source_provider_id: Option<String>,
}
impl ConnectionResult {
    pub fn to_value(&self) -> Value {
        let mut out = json!({
            "providerId": self.provider_id,
            "status": self.status,
        });
        let o = out.as_object_mut().expect("object");
        if let Some(r) = self.unavailable_reason {
            o.insert("unavailableReason".into(), json!(r));
        }
        if let Some(c) = self.current {
            o.insert("current".into(), json!(c));
        }
        if let Some(k) = &self.connection_key {
            o.insert("connectionKey".into(), json!(k));
        }
        if let Some(m) = &self.models {
            o.insert("models".into(), json!(m));
        }
        if let Some(e) = self.effective_at {
            o.insert("effectiveAt".into(), json!(e));
        }
        if self.reset_previous {
            o.insert("resetPrevious".into(), json!(true));
        }
        if let Some(s) = &self.entitlement_source_provider_id {
            o.insert("entitlementSourceProviderId".into(), json!(s));
        }
        out
    }
}

/// Host-injected ports (`AccountProviderConnectionResolverOptions`).
pub trait ConnectionHost {
    fn read_settings(&self) -> ServiceResult<ConnectionSettings>;
    /// Personal Coding Plan Key; the physical source is the host's choice.
    fn load_coding_plan_api_key(
        &self,
        provider_id: &str,
        family: &Family,
        account_identity: &str,
        force_refresh: bool,
    ) -> ServiceResult<Option<String>>;
    fn load_account_identity(&self, family: &Family) -> ServiceResult<Option<String>>;
    fn resolve_family_availability(
        &self,
        family: &Family,
        providers: &[AvailabilityProvider],
        selections: &Value,
    ) -> ServiceResult<HashMap<String, Availability>>;
}

/// Static access view of one configured provider (lenient parse of the
/// ProviderConfigSnapshot's access block; `entitled` is not required here).
#[derive(Debug, Clone)]
struct ConfiguredAccess {
    family: Family,
    mode: String,
}
impl ConfiguredAccess {
    fn from_config(config: &Value) -> Option<Option<ConfiguredAccess>> {
        // None = not a zhipu-account provider (skipped); Some(None) = zhipu-account
        // with missing accountType/mode (renders unavailable).
        let access = config.get("access")?;
        if access.get("type").and_then(Value::as_str) != Some("zhipu-account") {
            return None;
        }
        Some(match (
            access.get("accountType").and_then(Value::as_str).and_then(parse_family),
            access.get("mode").and_then(Value::as_str),
        ) {
            (Some(family), Some(mode)) => Some(ConfiguredAccess { family, mode: mode.to_string() }),
            _ => None,
        })
    }
}

fn parse_family(v: &str) -> Option<Family> {
    match v {
        "zai" => Some(Family::Zai),
        "bigmodel" => Some(Family::BigModel),
        _ => None,
    }
}

/// off-peak and highspeed are not standalone plans: they are execution entries derived
/// from a connected individual/team Coding Plan (ticket / highspeed-card JWT auth), so they
/// skip Coding Plan availability checks and mode matching.
fn is_coding_plan_derived_mode(mode: &str) -> bool {
    mode == "off-peak" || mode == "highspeed"
}

/// ProviderSettingsFacade prefixes login refresh reasons with `settings:`; match the tail
/// exactly so plain refreshes keep using the cached key.
fn is_credential_refresh_reason(reason: &str) -> bool {
    reason.contains("oauth-callback") || reason.split(':').next_back() == Some("oauth-login-entitlement")
}

/// Coding Plan reasons project to stable account-domain reasons; the UI depends only on
/// these and does not know the plan-query internals.
fn resolve_account_unavailable_reason(reason: UnavailableReason) -> &'static str {
    match reason {
        UnavailableReason::NotAuthenticated => "not-authenticated",
        UnavailableReason::NotConnected => "not-connected",
        UnavailableReason::AuthFailed => "credential-failed",
        UnavailableReason::NotEntitled => "not-entitled",
    }
}

/// `createAccountProviderConnectionResolver`.
pub struct AccountProviderConnectionResolver<H> {
    host: H,
    previous_scopes: Mutex<HashMap<String, String>>,
}
impl<H: ConnectionHost> AccountProviderConnectionResolver<H> {
    pub fn new(host: H) -> Self {
        Self { host, previous_scopes: Mutex::new(HashMap::new()) }
    }

    /// One resolution pass. `configured_providers` is the ProviderConfigSnapshot's
    /// entries as (providerId, config) pairs.
    pub fn resolve(
        &self,
        configured_providers: &[(String, Value)],
        reasons: &[String],
    ) -> ServiceResult<Vec<ConnectionResult>> {
        let settings = self.host.read_settings()?;
        let force_credential_refresh = reasons.iter().any(|r| is_credential_refresh_reason(r));

        // Memoized identity loads (the original memoizes the promise per family).
        let identity_memo: RefCell<HashMap<Family, Option<String>>> = RefCell::new(HashMap::new());
        let load_identity = |family: &Family| -> ServiceResult<Option<String>> {
            if let Some(v) = identity_memo.borrow().get(family) {
                return Ok(v.clone());
            }
            let normalized = self
                .host
                .load_account_identity(family)?
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            identity_memo.borrow_mut().insert(family.clone(), normalized.clone());
            Ok(normalized)
        };

        let mut availability_by_provider: HashMap<String, Availability> = HashMap::new();
        for family in [Family::Zai, Family::BigModel] {
            let configured: Vec<(&String, PlanKind)> = configured_providers
                .iter()
                .filter_map(|(provider_id, config)| match ConfiguredAccess::from_config(config) {
                    Some(Some(access))
                        if access.family == family && !is_coding_plan_derived_mode(&access.mode) =>
                    {
                        PlanKind::parse(&access.mode).map(|kind| (provider_id, kind))
                    }
                    _ => None,
                })
                .collect();
            if configured.is_empty() {
                continue;
            }
            // Legacy identity backfill only gates paid access; Start depends on login alone.
            let mut queryable = Vec::new();
            for (provider_id, kind) in configured {
                if settings.unresolved_families.contains(&family) && kind != PlanKind::StartPlan {
                    availability_by_provider.insert(provider_id.clone(), Availability::Unknown);
                    continue;
                }
                queryable.push((provider_id, kind));
            }
            if queryable.is_empty() {
                continue;
            }
            let Some(account_identity) = load_identity(&family)? else {
                for (provider_id, _) in queryable {
                    availability_by_provider.insert(
                        provider_id.clone(),
                        Availability::Unavailable { reason: UnavailableReason::NotConnected },
                    );
                }
                continue;
            };
            let mut availability_providers = Vec::with_capacity(queryable.len());
            for (provider_id, kind) in &queryable {
                let api_key = if *kind != PlanKind::TeamCodingPlan {
                    // .catch(() => null): key load failure degrades to a missing key.
                    self.host
                        .load_coding_plan_api_key(
                            provider_id,
                            &family,
                            &account_identity,
                            force_credential_refresh,
                        )
                        .unwrap_or(None)
                } else {
                    None
                };
                availability_providers.push(AvailabilityProvider {
                    provider_id: provider_id.to_string(),
                    family: family.clone(),
                    plan_kind: *kind,
                    api_key,
                });
            }
            let resolved =
                self.host
                    .resolve_family_availability(&family, &availability_providers, &settings.selections)?;
            for (provider_id, _) in queryable {
                availability_by_provider.insert(
                    provider_id.clone(),
                    resolved.get(provider_id).cloned().unwrap_or(Availability::Unknown),
                );
            }
        }

        let mut connections = Vec::new();
        let mut scopes: HashMap<String, String> = HashMap::new();
        for (provider_id, config) in configured_providers {
            let Some(maybe_access) = ConfiguredAccess::from_config(config) else { continue };
            let Some(access) = maybe_access else {
                connections.push(ConnectionResult {
                    provider_id: provider_id.clone(),
                    status: "unavailable",
                    unavailable_reason: None,
                    current: None,
                    connection_key: None,
                    models: None,
                    effective_at: None,
                    reset_previous: false,
                    entitlement_source_provider_id: None,
                });
                continue;
            };
            let selection = settings.selections.get(access.family.as_str());
            // last-known-good only holds for the same account + Team identity; a network
            // failure after an account switch must not resurrect the old entitlement.
            let team_scope = if (access.mode == "team-coding-plan" || is_coding_plan_derived_mode(&access.mode))
                && selection.and_then(|s| s.get("kind")).and_then(Value::as_str) == Some("team-coding-plan")
            {
                let sel = selection.expect("kind checked");
                json!([sel.get("organizationId").cloned().unwrap_or(Value::Null),
                       sel.get("projectId").cloned().unwrap_or(Value::Null),
                       sel.get("productId").cloned().unwrap_or(Value::Null)])
            } else {
                Value::Null
            };
            let scope = json!([load_identity(&access.family)?.map(Value::from).unwrap_or(Value::Null), team_scope])
                .to_string();
            scopes.insert(provider_id.clone(), scope.clone());
            let reset_previous = self
                .previous_scopes
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .get(provider_id)
                .map(|prev| prev != &scope)
                .unwrap_or(false);

            if is_coding_plan_derived_mode(&access.mode) {
                let selected_kind = selection.and_then(|s| s.get("kind")).and_then(Value::as_str);
                let entitlement_source = if settings.provider_family_domain.as_ref() == Some(&access.family)
                    && matches!(selected_kind, Some("individual-coding-plan") | Some("team-coding-plan"))
                {
                    configured_providers.iter().find(|(_, candidate)| {
                        matches!(ConfiguredAccess::from_config(candidate), Some(Some(c))
                            if c.family == access.family && c.mode == selected_kind.unwrap_or(""))
                    })
                } else {
                    None
                };
                let source_id = entitlement_source.map(|(id, _)| id.clone());
                let availability = source_id
                    .as_ref()
                    .map(|id| availability_by_provider.get(id).cloned().unwrap_or(Availability::Unknown));
                connections.push(ConnectionResult {
                    provider_id: provider_id.clone(),
                    status: availability.as_ref().map(Availability::kind).unwrap_or("unavailable"),
                    unavailable_reason: None,
                    current: None,
                    connection_key: None,
                    models: None,
                    effective_at: None,
                    reset_previous,
                    entitlement_source_provider_id: source_id,
                });
                continue;
            }

            let availability = availability_by_provider
                .get(provider_id)
                .cloned()
                .unwrap_or(Availability::Unknown);
            let (mut models, mut effective_at) = (None, None);
            match &availability {
                Availability::Available { models: Some(m) } => models = Some(m.clone()),
                Availability::Pending { effective_at: e, models: m } => {
                    models = Some(m.clone());
                    effective_at = Some(*e);
                }
                _ => {}
            }
            // Start follows the login identity; paid plans follow the connection selection.
            let current = settings.provider_family_domain.as_ref() == Some(&access.family)
                && if access.mode == "start-plan" {
                    load_identity(&access.family)?.is_some()
                } else {
                    selection.and_then(|s| s.get("kind")).and_then(Value::as_str) == Some(access.mode.as_str())
                };
            // Two Teams share a provider id, so observers compare the full identity inside
            // one snapshot; a manual plan/account switch must not read as plan expiry.
            let key_payload = json!([
                load_identity(&access.family)?.map(Value::from).unwrap_or(Value::Null),
                access.family.as_str(),
                if access.mode == "start-plan" {
                    json!({"kind": "start-plan"})
                } else {
                    selection.cloned().unwrap_or(Value::Null)
                },
            ])
            .to_string();
            let connection_key = format!("{:x}", Sha256::digest(key_payload.as_bytes()));
            connections.push(ConnectionResult {
                provider_id: provider_id.clone(),
                status: availability.kind(),
                // The reason ships with the result: without it the UI renders
                // "logged in but no plan" as "not connected".
                unavailable_reason: match &availability {
                    Availability::Unavailable { reason } => Some(resolve_account_unavailable_reason(*reason)),
                    _ => None,
                },
                current: Some(current),
                connection_key: Some(connection_key),
                models,
                effective_at,
                reset_previous,
                entitlement_source_provider_id: None,
            });
        }

        // Entitlement queries can span an account/plan switch: re-check identities and
        // settings before publishing, and do not advance previousScopes on failure, or the
        // next pass would treat an unpublished account as last-known-good.
        let captured: Vec<(Family, Option<String>)> = identity_memo.borrow().clone().into_iter().collect();
        for (family, captured_identity) in captured {
            let current = self
                .host
                .load_account_identity(&family)?
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            if current != captured_identity {
                return Err(ServiceError::Conflict(
                    "账号查询期间连接或身份发生变化，丢弃过期结果".into(),
                ));
            }
        }
        if self.host.read_settings()? != settings {
            return Err(ServiceError::Conflict(
                "账号查询期间连接或身份发生变化，丢弃过期结果".into(),
            ));
        }
        *self.previous_scopes.lock().unwrap_or_else(|p| p.into_inner()) = scopes;
        Ok(connections)
    }
}
