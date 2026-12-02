//! Host-side trait implementations (host_stores.rs) tests.
use reev_services::cipher::Cipher;
use reev_services::credential::CredentialService;
use reev_services::host_stores::{OfficialMcpCredentialResolver, ReevDataGenUiStore};
use reev_services::mcp_quota::{McpCredentialOutcome, OfficialMcpCredentialSource, OfficialMcpPlanScope};
use reev_services::remote_projects::{RemoteCredentialStore, RemoteProjectMembershipStore, RemoteProjectsService};
use reev_services::rpc::Services;
use serde_json::json;
use std::sync::Arc;

fn dirs() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

#[test]
fn membership_store_over_remote_projects_service() {
    let t = dirs();
    let svc = RemoteProjectsService::open(&t.path().join("remote.sqlite"), true).unwrap();
    // readDirectory starts empty
    let dir = svc.read_directory().unwrap();
    assert!(dir["hosts"].as_array().map(|h| h.is_empty()).unwrap_or(true));
    // saveHost stores the host and returns it with a membershipId
    let host = svc.save_host("remote:server:srv-1", &json!({"kind": "ssh", "host": "example.test", "username": "user"})).unwrap();
    assert_eq!(host["id"], "remote:server:srv-1");
    let membership = host["membershipId"].clone();
    assert!(membership.is_string());
    // bindHost with a mismatched membership id binds nothing
    let bound = svc.bind_host("remote:server:srv-1", &json!("wrong-membership"), "remote:server:srv-1", None).unwrap();
    assert!(!bound);
    // with the stored membership id it binds
    let bound = svc.bind_host("remote:server:srv-1", &membership, "remote:server:srv-1", None).unwrap();
    assert!(bound);
}

#[test]
fn remote_credential_store_is_the_encrypted_store() {
    let t = dirs();
    let creds = CredentialService::new(t.path().join("credentials.json"), Cipher::from_secret("test secret"));
    RemoteCredentialStore::save(&creds, "remote:server:srv-1:token", "tok-abc").unwrap();
    assert_eq!(RemoteCredentialStore::load(&creds, "remote:server:srv-1:token").unwrap().as_deref(), Some("tok-abc"));
    // ciphertext at rest: the token must not appear in the file bytes
    let raw = std::fs::read(t.path().join("credentials.json")).unwrap();
    assert!(!String::from_utf8_lossy(&raw).contains("tok-abc"));
    // the file is private
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(t.path().join("credentials.json")).unwrap().permissions().mode() & 0o777, 0o600);
    }
}

#[test]
fn gen_ui_state_store_over_reev_data() {
    let t = dirs();
    let store = Arc::new(ReevDataGenUiStore::open(&t.path().join("gen-ui.sqlite")).unwrap());
    let mut svcs = Services::open(&t.path().join("hub-state"), Cipher::from_secret("test secret"), vec![]);
    svcs.enable_gen_ui(store);
    let target = json!({"workspacePath": "/ws/demo", "sessionId": "s1", "path": "/ws/demo/.zcode/gen-ui/counter.html"});
    svcs.call("gen-ui", "setState", &[json!({"target": target, "state": {"modelContent": {"count": 1}}})]).unwrap();
    let state = svcs.call("gen-ui", "getState", &[target]).unwrap();
    assert_eq!(state["modelContent"]["count"], 1);
    let list = svcs.call("gen-ui", "listState", &[json!({"workspacePath": "/ws/demo", "sessionId": "s1"})]).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);
    // persistence: a second store over the same file sees the record
    let store2 = ReevDataGenUiStore::open(&t.path().join("gen-ui.sqlite")).unwrap();
    let rec = reev_services::gen_ui::GenUiStateStore::read_record(
        &store2,
        &reev_services::gen_ui::build_gen_ui_scope_key(&json!({"workspacePath": "/ws/demo", "sessionId": "s1"})).unwrap(),
        "/ws/demo/.zcode/gen-ui/counter.html",
    )
    .unwrap();
    assert!(rec.is_some());
}

#[test]
fn official_mcp_credential_resolver_paths() {
    let t = dirs();
    let creds = Arc::new(CredentialService::new(t.path().join("credentials.json"), Cipher::from_secret("test secret")));

    // no active provider -> unavailable, no request possible
    let r = OfficialMcpCredentialResolver::new(creds.clone(), || None, |_| None);
    assert!(matches!(r.resolve(), Ok(McpCredentialOutcome::Unavailable { .. })));

    // active provider but no stored JWT -> unavailable (incomplete login, not "no plan")
    let r = OfficialMcpCredentialResolver::new(creds.clone(), || Some("zai".to_string()), |_| Some(OfficialMcpPlanScope::Personal));
    assert!(matches!(r.resolve(), Ok(McpCredentialOutcome::Unavailable { .. })));

    // personal scope: Authorization + PERSONAL target type
    creds.save("oauth:zai:access_token", "jwt-1").unwrap();
    let r = OfficialMcpCredentialResolver::new(creds.clone(), || Some("zai".to_string()), |_| Some(OfficialMcpPlanScope::Personal));
    let Ok(McpCredentialOutcome::Ok(snap)) = r.resolve() else { panic!("expected Ok") };
    assert_eq!(snap.provider_family, "zai");
    assert!(snap.auth_headers.contains(&("Authorization".to_string(), "Bearer jwt-1".to_string())));
    assert!(snap.auth_headers.contains(&("Bigmodel-Target-Type".to_string(), "PERSONAL".to_string())));

    // team scope is atomic: both ids -> org+project headers; one missing -> neither
    let team = OfficialMcpPlanScope::Team { organization_id: Some("org-1".into()), project_id: Some("proj-1".into()) };
    let r = OfficialMcpCredentialResolver::new(creds.clone(), || Some("zai".to_string()), move |_| Some(team.clone()));
    let Ok(McpCredentialOutcome::Ok(snap)) = r.resolve() else { panic!("expected Ok") };
    assert!(snap.auth_headers.contains(&("Bigmodel-Target-Type".to_string(), "TEAM".to_string())));
    assert!(snap.auth_headers.contains(&("Bigmodel-Organization".to_string(), "org-1".to_string())));
    assert!(snap.auth_headers.contains(&("Bigmodel-Project".to_string(), "proj-1".to_string())));

    let half = OfficialMcpPlanScope::Team { organization_id: Some("org-1".into()), project_id: None };
    let r = OfficialMcpCredentialResolver::new(creds.clone(), || Some("zai".to_string()), move |_| Some(half.clone()));
    let Ok(McpCredentialOutcome::Ok(snap)) = r.resolve() else { panic!("expected Ok") };
    assert!(snap.auth_headers.contains(&("Bigmodel-Target-Type".to_string(), "TEAM".to_string())));
    assert!(!snap.auth_headers.iter().any(|(k, _)| k == "Bigmodel-Organization"));
    assert!(!snap.auth_headers.iter().any(|(k, _)| k == "Bigmodel-Project"));

    // no cross-family fallback: a bigmodel request does not see the zai token
    let r = OfficialMcpCredentialResolver::new(creds.clone(), || Some("bigmodel".to_string()), |_| Some(OfficialMcpPlanScope::Personal));
    assert!(matches!(r.resolve(), Ok(McpCredentialOutcome::Unavailable { .. })));
}
