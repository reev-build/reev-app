use reev_services::cipher::Cipher;
use reev_services::credential::CredentialService;
use reev_services::model_provider::*;
use serde_json::json;
use std::sync::Arc;

fn store() -> (tempfile::TempDir, Arc<CredentialService>) {
    let tmp = tempfile::tempdir().unwrap();
    let svc = Arc::new(CredentialService::new(tmp.path().join("credentials.json"), Cipher::from_secret("test-secret")));
    (tmp, svc)
}

#[test]
fn credential_key_scopes_match_the_physical_layout() {
    let k = account_provider_credential_key(&AccountProviderCredentialScope::StartPlan {
        provider_id: "zai-api".into(),
        account_identity: "user 1".into(),
    })
    .unwrap();
    assert_eq!(k, "account-provider:start-plan:zai-api:account:user%201:api-key");
    let k = account_provider_credential_key(&AccountProviderCredentialScope::IndividualCodingPlan {
        provider_id: "p".into(),
        account_identity: "a".into(),
    })
    .unwrap();
    assert_eq!(k, "account-provider:coding-plan:p:account:a:api-key");
    let k = account_provider_credential_key(&AccountProviderCredentialScope::TeamCodingPlan {
        provider_id: "p".into(),
        account_identity: "a".into(),
        product_id: "prod".into(),
        organization_id: "org".into(),
        project_id: "proj".into(),
    })
    .unwrap();
    assert_eq!(k, "account-provider:team:p:prod:org:proj:account:a:api-key");
    assert!(account_provider_credential_key(&AccountProviderCredentialScope::StartPlan { provider_id: " ".into(), account_identity: "a".into() }).is_err());
}

#[test]
fn credential_store_normalizes_and_empty_save_deletes() {
    let (_tmp, svc) = store();
    let s = AccountProviderCredentialStore::new(svc);
    assert_eq!(s.load_api_key("k").unwrap(), None);
    s.save_api_key("k", "  key-1 ").unwrap();
    assert_eq!(s.load_api_key("k").unwrap().as_deref(), Some("key-1"));
    s.save_api_key("k", "   ").unwrap();
    assert_eq!(s.load_api_key("k").unwrap(), None, "saving blank deletes");
    assert!(s.load_api_key("  ").is_err());
}

#[test]
fn invalidation_reason_only_for_account_keys() {
    assert_eq!(account_provider_invalidation_reason(&["theme"]), None);
    assert_eq!(
        account_provider_invalidation_reason(&["zcodeEndpointOrigin", "providerFamilyDomain"]).as_deref(),
        Some("settings:zcodeEndpointOrigin,providerFamilyDomain")
    );
}

#[test]
fn pick_org_and_project_filters_team_projects_and_prefers_defaults() {
    let info = json!({"organizations": [
        {"organizationId": "o1", "organizationName": "x", "projects": [
            {"projectId": "t1", "projectType": 2},
        ]},
        {"organizationId": "o2", "organizationName": "默认机构 (corp)", "projects": [
            {"projectId": "p1", "projectName": "misc"},
            {"projectId": "p2", "projectName": "默认项目"},
        ]},
    ]});
    assert_eq!(pick_org_and_project(&info), Some(("o2".to_string(), "p2".to_string())));
    let team_only = json!({"organizations": [{"organizationId": "o", "projects": [{"projectId": "t", "projectType": "2"}]}]});
    assert_eq!(pick_org_and_project(&team_only), None);
    assert_eq!(pick_org_and_project(&json!({})), None);
}

#[test]
fn provisioning_credential_allowlist_reads_and_lists() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("credentials.json");
    let cipher = Cipher::from_secret("pw");
    let mut m = serde_json::Map::new();
    m.insert("oauth:zai:access_token".into(), json!(cipher.encrypt("tok")));
    m.insert("oauth:zai:refresh_token".into(), json!(cipher.encrypt("   ")));
    m.insert("unrelated:key".into(), json!("not-even-encrypted"));
    std::fs::write(&path, serde_json::to_string(&m).unwrap()).unwrap();
    let entries = read_provisioning_credentials(&path, &cipher).unwrap();
    assert_eq!(entries, vec![("oauth:zai:access_token".to_string(), "tok".to_string())]);
    let mut keys = list_provider_provisioning_credential_keys(&path).unwrap();
    keys.sort();
    assert_eq!(keys, vec!["oauth:zai:access_token", "oauth:zai:refresh_token"]);
    assert!(read_provisioning_credentials(&tmp.path().join("missing.json"), &cipher).unwrap().is_empty());
    // non-string allowlist value fails the whole read
    let mut bad = serde_json::Map::new();
    bad.insert("zcodejwttoken".into(), json!(42));
    std::fs::write(&path, serde_json::to_string(&bad).unwrap()).unwrap();
    assert!(read_provisioning_credentials(&path, &cipher).is_err());
}

#[test]
fn off_peak_view_filters_to_fixed_hidden_providers() {
    let registry = json!({
        "revision": 7,
        "providers": [
            {"providerId": "account:zai-offpeak-idle-plan", "providerName": "Z", "templateId": "t", "config": {"visibility": "hidden"}, "models": [{"modelId": "m1", "config": {"x": 1}}]},
            {"providerId": "account:zai-offpeak-idle-plan", "providerName": "dupe-but-visible", "templateId": "t", "config": {"visibility": "visible"}, "models": []},
            {"providerId": "other-hidden", "providerName": "H", "templateId": "t", "config": {"visibility": "hidden"}, "models": []},
        ],
    });
    let view = build_off_peak_model_selection_view(&registry);
    assert_eq!(view["revision"], 7);
    let providers = view["providers"].as_array().unwrap();
    assert_eq!(providers.len(), 1);
    assert_eq!(providers[0]["providerId"], "account:zai-offpeak-idle-plan");
    assert_eq!(providers[0]["models"][0]["modelId"], "m1");
}

#[test]
fn connectivity_adapter_normalizes_outcomes() {
    let ok = test_provider_settings_connectivity(&|_, _, _, _| Ok(()), "/w", None, "p", "m");
    assert_eq!(ok, json!({"success": true}));
    let bad = test_provider_settings_connectivity(&|_, _, _, _| Err("boom".into()), "/w", Some("id"), "p", "m");
    assert_eq!(bad, json!({"success": false, "error": {"message": "boom"}}));
}
