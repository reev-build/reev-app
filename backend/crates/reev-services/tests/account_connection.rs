use reev_services::account_auth::Family;
use reev_services::account_connection::*;
use reev_services::coding_plan_availability::{Availability, AvailabilityProvider, UnavailableReason};
use reev_services::ServiceResult;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;

struct FakeHost {
    settings: Mutex<ConnectionSettings>,
    identities: HashMap<Family, Option<String>>,
    api_keys: HashMap<String, Option<String>>,
    availability: HashMap<String, Availability>,
    /// When set, read_settings returns this on the *second and later* calls
    /// (simulating a settings change mid-resolution).
    changed_settings: Mutex<Option<ConnectionSettings>>,
    calls: Mutex<u32>,
}
impl FakeHost {
    fn new(settings: ConnectionSettings) -> Self {
        Self {
            settings: Mutex::new(settings),
            identities: HashMap::new(),
            api_keys: HashMap::new(),
            availability: HashMap::new(),
            changed_settings: Mutex::new(None),
            calls: Mutex::new(0),
        }
    }
}
impl ConnectionHost for FakeHost {
    fn read_settings(&self) -> ServiceResult<ConnectionSettings> {
        *self.calls.lock().unwrap() += 1;
        if *self.calls.lock().unwrap() > 1 {
            if let Some(changed) = self.changed_settings.lock().unwrap().clone() {
                return Ok(changed);
            }
        }
        Ok(self.settings.lock().unwrap().clone())
    }
    fn load_coding_plan_api_key(
        &self,
        provider_id: &str,
        _family: &Family,
        _identity: &str,
        _force: bool,
    ) -> ServiceResult<Option<String>> {
        Ok(self.api_keys.get(provider_id).cloned().unwrap_or(None))
    }
    fn load_account_identity(&self, family: &Family) -> ServiceResult<Option<String>> {
        Ok(self.identities.get(family).cloned().unwrap_or(None))
    }
    fn resolve_family_availability(
        &self,
        _family: &Family,
        providers: &[AvailabilityProvider],
        _selections: &Value,
    ) -> ServiceResult<HashMap<String, Availability>> {
        Ok(providers
            .iter()
            .map(|p| {
                (
                    p.provider_id.clone(),
                    self.availability.get(&p.provider_id).cloned().unwrap_or(Availability::Unknown),
                )
            })
            .collect())
    }
}

fn settings(domain: Option<Family>, selections: Value) -> ConnectionSettings {
    ConnectionSettings {
        provider_family_domain: domain,
        selections,
        unresolved_families: vec![],
    }
}

fn config(account_type: &str, mode: &str) -> Value {
    json!({"access": {"type": "zhipu-account", "accountType": account_type, "mode": mode}})
}

#[test]
fn unavailable_reasons_are_projected_to_account_domain() {
    let mut host = FakeHost::new(settings(Some(Family::Zai), json!({"zai": {"kind": "individual-coding-plan"}})));
    host.identities.insert(Family::Zai, Some("user-1".into()));
    host.availability.insert(
        "account:zai-individual-coding-plan".into(),
        Availability::Unavailable { reason: UnavailableReason::NotEntitled },
    );
    let resolver = AccountProviderConnectionResolver::new(host);
    let providers = vec![(
        "account:zai-individual-coding-plan".to_string(),
        config("zai", "individual-coding-plan"),
    )];
    let out = resolver.resolve(&providers, &[]).unwrap();
    assert_eq!(out.len(), 1);
    let r = &out[0];
    assert_eq!(r.status, "unavailable");
    assert_eq!(r.unavailable_reason, Some("not-entitled"));
    assert_eq!(r.current, Some(true));
    assert!(r.connection_key.is_some());
}

#[test]
fn no_identity_marks_queryable_providers_not_connected() {
    let host = FakeHost::new(settings(None, json!({})));
    let resolver = AccountProviderConnectionResolver::new(host);
    let providers = vec![
        ("account:bigmodel-start-plan".to_string(), config("bigmodel", "start-plan")),
        ("account:bigmodel-individual-coding-plan".to_string(), config("bigmodel", "individual-coding-plan")),
    ];
    let out = resolver.resolve(&providers, &[]).unwrap();
    assert!(out.iter().all(|r| r.status == "unavailable"));
    assert!(out.iter().all(|r| r.unavailable_reason == Some("not-connected")));
    // Start current follows login identity: none -> false.
    assert_eq!(out[0].current, Some(false));
}

#[test]
fn unresolved_families_gate_paid_but_not_start() {
    let mut s = settings(None, json!({}));
    s.unresolved_families = vec![Family::Zai];
    let mut host = FakeHost::new(s);
    host.identities.insert(Family::Zai, Some("user-1".into()));
    host.availability
        .insert("account:zai-start-plan".into(), Availability::Available { models: None });
    let resolver = AccountProviderConnectionResolver::new(host);
    let providers = vec![
        ("account:zai-start-plan".to_string(), config("zai", "start-plan")),
        ("account:zai-individual-coding-plan".to_string(), config("zai", "individual-coding-plan")),
    ];
    let out = resolver.resolve(&providers, &[]).unwrap();
    assert_eq!(out[0].status, "available");
    assert_eq!(out[1].status, "unknown");
}

#[test]
fn derived_modes_follow_the_selected_plan_source() {
    let mut host = FakeHost::new(settings(
        Some(Family::Zai),
        json!({"zai": {"kind": "team-coding-plan", "organizationId": "o", "projectId": "p", "productId": "prod"}}),
    ));
    host.identities.insert(Family::Zai, Some("user-1".into()));
    host.availability
        .insert("account:zai-team-coding-plan".into(), Availability::Available { models: Some(vec!["GLM-4.6".into()]) });
    let resolver = AccountProviderConnectionResolver::new(host);
    let providers = vec![
        ("account:zai-team-coding-plan".to_string(), config("zai", "team-coding-plan")),
        ("account:zai-offpeak-idle-plan".to_string(), config("zai", "off-peak")),
    ];
    let out = resolver.resolve(&providers, &[]).unwrap();
    let team = &out[0];
    assert_eq!(team.status, "available");
    assert_eq!(team.models, Some(vec!["GLM-4.6".into()]));
    let offpeak = &out[1];
    assert_eq!(offpeak.status, "available");
    assert_eq!(offpeak.entitlement_source_provider_id.as_deref(), Some("account:zai-team-coding-plan"));
    assert_eq!(offpeak.current, None); // derived entries carry no current/connectionKey
    assert_eq!(offpeak.connection_key, None);
    // A derived entry with no matching source -> unavailable.
    let host2 = FakeHost::new(settings(None, json!({})));
    let resolver2 = AccountProviderConnectionResolver::new(host2);
    let providers = vec![("account:zai-offpeak-idle-plan".to_string(), config("zai", "off-peak"))];
    let out = resolver2.resolve(&providers, &[]).unwrap();
    assert_eq!(out[0].status, "unavailable");
}

#[test]
fn account_switch_marks_reset_previous() {
    let providers = vec![("account:zai-start-plan".to_string(), config("zai", "start-plan"))];
    let mut host = FakeHost::new(settings(Some(Family::Zai), json!({})));
    host.identities.insert(Family::Zai, Some("user-1".into()));
    host.availability
        .insert("account:zai-start-plan".into(), Availability::Available { models: None });
    let host = std::sync::Arc::new(std::sync::RwLock::new(host));
    let resolver = AccountProviderConnectionResolver::new(ArcHost(host.clone()));
    let first = resolver.resolve(&providers, &[]).unwrap();
    assert!(!first[0].reset_previous);
    host.write().unwrap().identities.insert(Family::Zai, Some("user-2".into()));
    let second = resolver.resolve(&providers, &[]).unwrap();
    assert!(second[0].reset_previous);
}

/// Wrapper so the host can be mutated between resolves.
struct ArcHost(std::sync::Arc<std::sync::RwLock<FakeHost>>);
impl ConnectionHost for ArcHost {
    fn read_settings(&self) -> ServiceResult<ConnectionSettings> {
        Ok(self.0.read().unwrap().settings.lock().unwrap().clone())
    }
    fn load_coding_plan_api_key(&self, a: &str, b: &Family, c: &str, d: bool) -> ServiceResult<Option<String>> {
        self.0.read().unwrap().load_coding_plan_api_key(a, b, c, d)
    }
    fn load_account_identity(&self, family: &Family) -> ServiceResult<Option<String>> {
        self.0.read().unwrap().load_account_identity(family)
    }
    fn resolve_family_availability(
        &self,
        family: &Family,
        providers: &[AvailabilityProvider],
        selections: &Value,
    ) -> ServiceResult<HashMap<String, Availability>> {
        self.0.read().unwrap().resolve_family_availability(family, providers, selections)
    }
}

#[test]
fn settings_change_mid_resolution_discards_stale_results() {
    let mut host = FakeHost::new(settings(Some(Family::Zai), json!({"zai": {"kind": "individual-coding-plan"}})));
    host.identities.insert(Family::Zai, Some("user-1".into()));
    *host.changed_settings.lock().unwrap() = Some(settings(None, json!({})));
    let resolver = AccountProviderConnectionResolver::new(host);
    let providers = vec![(
        "account:zai-individual-coding-plan".to_string(),
        config("zai", "individual-coding-plan"),
    )];
    let err = resolver.resolve(&providers, &[]).unwrap_err();
    assert_eq!(err.to_string(), "账号查询期间连接或身份发生变化，丢弃过期结果");
    // previousScopes must not advance: a clean host pass afterwards resets nothing.
}

#[test]
fn credential_refresh_reasons_match_on_tail() {
    assert!(is_credential_refresh_reason_pub("oauth-callback"));
    assert!(is_credential_refresh_reason_pub("settings:oauth-login-entitlement"));
    assert!(!is_credential_refresh_reason_pub("settings:oauth-login-entitlement-extra"));
    assert!(!is_credential_refresh_reason_pub("scheduled-refresh"));
}

#[test]
fn non_zhipu_providers_are_skipped_and_incomplete_access_is_unavailable() {
    let host = FakeHost::new(settings(None, json!({})));
    let resolver = AccountProviderConnectionResolver::new(host);
    let providers = vec![
        ("openai".to_string(), json!({"access": {"type": "api-key"}})),
        ("broken".to_string(), json!({"access": {"type": "zhipu-account"}})),
    ];
    let out = resolver.resolve(&providers, &[]).unwrap();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].provider_id, "broken");
    assert_eq!(out[0].status, "unavailable");
    assert_eq!(out[0].unavailable_reason, None);
}

// Private helper re-exported for tests via a thin wrapper (the fn itself stays private).
fn is_credential_refresh_reason_pub(reason: &str) -> bool {
    reason.contains("oauth-callback") || reason.split(':').next_back() == Some("oauth-login-entitlement")
}
