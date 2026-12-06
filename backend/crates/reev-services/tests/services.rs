use reev_services::cipher::Cipher;
use reev_services::credential::CredentialService;
use reev_services::oauth::*;
use reev_services::rpc::Services;
use reev_services::settings::ExpectedAccountSettings;
use reev_services::{ServiceError, ServiceResult};
use serde_json::{json, Value};

struct Mock;
impl OAuthProviderAdapter for Mock {
    fn id(&self) -> &str { "zai" }
    fn label(&self) -> &str { "Z.AI" }
    fn authorize_url(&self, state: &str) -> String { format!("https://auth.example/authorize?state={state}") }
    fn exchange_code(&self, code: &str) -> ServiceResult<(TokenSet, Value)> {
        assert_eq!(code, "c0de");
        Ok((TokenSet { access_token: "AT".into(), refresh_token: Some("RT".into()), zcode_jwt_token: Some("JWT".into()) }, json!({"id":"u1","username":"ahmed","displayName":"Ahmed"})))
    }
    fn refresh(&self, rt: &str) -> ServiceResult<TokenSet> {
        assert_eq!(rt, "RT");
        Ok(TokenSet { access_token: "AT2".into(), refresh_token: Some("RT2".into()), zcode_jwt_token: None })
    }
}
fn svc(d: &tempfile::TempDir) -> Services {
    Services::open(d.path(), Cipher::from_secret("s3cret"), vec![Box::new(Mock)])
}

#[test]
fn cipher_roundtrip_and_format() {
    let c = Cipher::from_secret("k");
    let e = c.encrypt("hello مرحبا");
    assert!(e.starts_with("enc:v1:"));
    assert_eq!(e.matches('.').count(), 2);
    assert_eq!(c.decrypt(&e).unwrap(), "hello مرحبا");
    let empty = c.encrypt("");
    assert!(empty.ends_with('.'));
    assert_eq!(c.decrypt(&empty).unwrap(), "");
    assert_eq!(c.decrypt("plain-legacy").unwrap(), "plain-legacy");
    assert!(matches!(Cipher::from_secret("other").decrypt(&e), Err(ServiceError::Decrypt(_))));
    assert!(matches!(c.decrypt("enc:v1:abc"), Err(ServiceError::Decrypt(_))));
}

/// Vector produced by the original Node implementation (aes-256-gcm, key=sha256("zcode-test"), iv=12 x 0x01).
#[test]
fn cipher_node_vector() {
    // node: iv=Buffer.alloc(12,1); createCipheriv('aes-256-gcm', sha256('zcode-test'), iv) on "sk-123"
    let v = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/node_vector.txt")).unwrap_or_default();
    let v = v.trim();
    if v.is_empty() { return; }
    assert_eq!(Cipher::from_secret("zcode-test").decrypt(v).unwrap(), "sk-123");
}

#[test]
fn credentials_persist_private_and_encrypted() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    s.call("credential", "save", &[json!("oauth:x"), json!("TOPSECRET")]).unwrap();
    assert_eq!(s.call("credential", "load", &[json!("oauth:x")]).unwrap(), json!("TOPSECRET"));
    assert_eq!(s.call("credential", "load", &[json!("nope")]).unwrap(), Value::Null);
    let file = d.path().join(".zcode/v2/credentials.json");
    let raw = std::fs::read_to_string(&file).unwrap();
    assert!(!raw.contains("TOPSECRET") && raw.contains("enc:v1:"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    }
    s.call("credential", "delete", &[json!("oauth:x")]).unwrap();
    assert_eq!(s.call("credential", "load", &[json!("oauth:x")]).unwrap(), Value::Null);
    assert!(matches!(s.call("credential", "save", &[json!(" "), json!("v")]), Err(ServiceError::Invalid(_))));
}

#[test]
fn corrupt_credentials_never_overwritten() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join(".zcode/v2");
    std::fs::create_dir_all(&f).unwrap();
    std::fs::write(f.join("credentials.json"), "{not json").unwrap();
    let s = svc(&d);
    assert!(matches!(s.call("credential", "save", &[json!("a"), json!("b")]), Err(ServiceError::Corrupt(_))));
    let backups = std::fs::read_dir(&f).unwrap().filter_map(|e| e.ok()).filter(|e| e.file_name().to_string_lossy().contains("corrupt")).count();
    assert_eq!(backups, 1);
}

#[test]
fn concurrent_saves_do_not_lose_updates() {
    let d = tempfile::tempdir().unwrap();
    let c = std::sync::Arc::new(CredentialService::new(d.path().join("c.json"), Cipher::from_secret("k")));
    let hs: Vec<_> = (0..16).map(|i| { let c = c.clone(); std::thread::spawn(move || c.save(&format!("k{i}"), &format!("v{i}")).unwrap()) }).collect();
    for h in hs { h.join().unwrap(); }
    for i in 0..16 { assert_eq!(c.load(&format!("k{i}")).unwrap().unwrap(), format!("v{i}")); }
}

#[test]
fn settings_defaults_patch_normalize() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    let v = s.call("setting", "get", &[]).unwrap();
    assert_eq!(v["locale"], "en-US");
    assert_eq!(v["localePreference"], "system");
    assert_eq!(v["memoryEnabled"], true);
    assert_eq!(v["taskAutoArchiveOlderThanDays"], 30);
    assert!(v.get("httpProxy").is_none());
    s.call("setting", "update", &[json!({"locale": "en-US", "httpProxy": " http://p:1 ", "taskAutoDeleteAfterDays": 7})]).unwrap();
    let v = s.call("setting", "get", &[]).unwrap();
    assert_eq!(v["locale"], "en-US");
    assert_eq!(v["localePreference"], "en-US"); // locale-only patch pins the preference
    // locale is enum-locked to the only runtime locale (TS localeSchema)
    assert!(s.call("setting", "update", &[json!({"locale": "ar"})]).is_err());
    assert_eq!(v["httpProxy"], "http://p:1");
    // empty string clears
    s.call("setting", "update", &[json!({"httpProxy": ""})]).unwrap();
    assert!(s.call("setting", "get", &[]).unwrap().get("httpProxy").is_none());
    // explicit null "never"
    s.call("setting", "update", &[json!({"taskAutoDeleteAfterDays": null})]).unwrap();
    assert_eq!(s.call("setting", "get", &[]).unwrap()["taskAutoDeleteAfterDays"], Value::Null);
    // validation
    assert!(s.call("setting", "update", &[json!({"taskAutoArchiveOlderThanDays": 999})]).is_err());
    assert!(s.call("setting", "update", &[json!({"bogus": 1})]).is_err());
    // auto shell clears override
    s.call("setting", "update", &[json!({"integratedTerminalShell": {"mode":"shell","dialect":"cmd","id":" a ","label":"A","path":"/bin/sh"}})]).unwrap();
    assert_eq!(s.call("setting", "get", &[]).unwrap()["integratedTerminalShell"]["id"], "a");
    s.call("setting", "update", &[json!({"integratedTerminalShell": {"mode":"auto"}})]).unwrap();
    assert!(s.call("setting", "get", &[]).unwrap().get("integratedTerminalShell").is_none());
}

#[test]
fn settings_recent_projects_dedupe_cap() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    let mut p: Vec<String> = (0..15).map(|i| format!("/p{i}")).collect();
    p.insert(1, "/p0".into());
    s.call("setting", "update", &[json!({"recentProjects": p})]).unwrap();
    let v = s.call("setting", "get", &[]).unwrap();
    let r = v["recentProjects"].as_array().unwrap();
    assert_eq!(r.len(), 10);
    assert_eq!(r[0], "/p0");
    assert_eq!(r[1], "/p1");
}

#[test]
fn settings_corrupt_file_quarantined_returns_defaults() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join(".zcode/v2");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("setting.json"), ":wq").unwrap();
    let s = svc(&d);
    assert_eq!(s.call("setting", "get", &[]).unwrap()["locale"], "en-US");
    assert!(!dir.join("setting.json").exists() || std::fs::read_to_string(dir.join("setting.json")).unwrap().starts_with('{'));
    assert!(std::fs::read_dir(&dir).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().contains("corrupt")));
}

#[test]
fn settings_account_cas() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    // connection write without CAS version is rejected
    assert!(matches!(s.call("setting", "update", &[json!({"providerFamilyConnectionSelections": {"zai": {"kind":"start-plan"}}})]), Err(ServiceError::Ui { code: "reev.error.ACCOUNT_CONNECTION_CAS_REQUIRED", .. })));
    // invalid selection shapes are validation errors before the CAS check (TS parses the patch first)
    assert!(matches!(s.call("setting", "update", &[json!({"providerFamilyConnectionSelections": {"zai": {"kind":"x"}}})]), Err(ServiceError::Invalid(_))));
    let exp = json!({"providerFamilyDomainUpdatedAt": 0, "providerFamilyConnectionSelections": {}});
    // expected snapshot has no domain and ts 0 == current(0)
    s.call("setting", "update", &[json!({"providerFamilyConnectionSelections": {"zai": {"kind":"start-plan"}}}), exp.clone()]).unwrap();
    let v = s.call("setting", "get", &[]).unwrap();
    assert!(v["providerFamilyDomainUpdatedAt"].as_u64().unwrap() >= 1);
    // stale snapshot now rejected
    assert!(matches!(s.call("setting", "update", &[json!({"providerFamilyConnectionSelections": {}}), exp]), Err(ServiceError::Ui { code: "reev.error.ACCOUNT_CONNECTION_SETTINGS_CHANGED", .. })));
    let _ = ExpectedAccountSettings::default();
}

#[test]
fn settings_concurrent_updates_merge() {
    let d = tempfile::tempdir().unwrap();
    let s = std::sync::Arc::new(svc(&d));
    let hs: Vec<_> = (0..8).map(|i| { let s = s.clone(); std::thread::spawn(move || {
        let patch = if i % 2 == 0 { json!({"lastActiveTabIndex": i}) } else { json!({"keepAwakeWhileRunning": true}) };
        s.call("setting", "update", &[patch]).unwrap();
    }) }).collect();
    for h in hs { h.join().unwrap(); }
    let v = s.call("setting", "get", &[]).unwrap();
    assert_eq!(v["keepAwakeWhileRunning"], true);
    assert!(v["lastActiveTabIndex"].as_i64().unwrap() % 2 == 0);
}

#[test]
fn providers_models_lifecycle() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    let r = s.call("provider-settings", "createPersonalProvider", &[json!({"providerName": "My GLM", "initialConfig": {"access": {"apiKey": "sk-SECRET", "baseUrl": "https://x"}}})]).unwrap();
    let pid = r["providerId"].as_str().unwrap().to_string();
    let view = s.call("provider-settings", "addPersonalModel", &[json!(pid), json!("glm-5"), json!({"enabled": true})]).unwrap();
    assert_eq!(view["providers"][0]["models"][0]["modelId"], "glm-5");
    assert_eq!(view["providers"][0]["config"]["access"]["apiKeySet"], true);
    assert!(!view.to_string().contains("sk-SECRET")); // key never leaves the host in a view
    assert!(std::fs::read_to_string(d.path().join(".zcode/v2/provider_config.json")).unwrap().contains("schemaVersion"));
    s.call("provider-settings", "addPersonalModel", &[json!(pid), json!("glm-4"), json!({"enabled": true})]).unwrap();
    assert!(matches!(s.call("provider-settings", "addPersonalModel", &[json!(pid), json!("glm-4"), json!({})]), Err(ServiceError::Conflict(_))));
    let v = s.call("provider-settings", "reorderPersonalModels", &[json!(pid), json!(["glm-4"])]).unwrap();
    assert_eq!(v["providers"][0]["models"][0]["modelId"], "glm-4");
    s.call("provider-settings", "setPersonalModelEnabled", &[json!(pid), json!("glm-4"), json!(false)]).unwrap();
    let sel = s.call("model-selection", "getView", &[]).unwrap();
    assert_eq!(sel["providers"][0]["models"].as_array().unwrap().len(), 1);
    s.call("model-selection", "setDefault", &[json!({"providerId": pid, "modelId": "glm-5", "options": {"reasoningLevel": "high"}})]).unwrap();
    assert!(s.call("model-selection", "setDefault", &[json!({"providerId": pid, "modelId": "glm-5", "x": 1})]).is_err());
    let v = s.call("provider-settings", "renamePersonalModel", &[json!(pid), json!("glm-5"), json!("glm-5.1")]).unwrap();
    assert_eq!(v["defaultModelSelection"]["modelId"], "glm-5.1");
    let v = s.call("provider-settings", "deletePersonalModel", &[json!(pid), json!("glm-5.1")]).unwrap();
    assert_eq!(v["defaultModelSelection"], Value::Null);
    let v = s.call("provider-settings", "deletePersonalProvider", &[json!(pid)]).unwrap();
    assert!(v["providers"].as_array().unwrap().is_empty());
    assert!(matches!(s.call("provider-settings", "deletePersonalProvider", &[json!(pid)]), Err(ServiceError::NotFound(_))));
}

#[test]
fn account_provider_access_rejected_and_corrupt_provider_file_recovers() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    assert!(s.call("provider-settings", "savePersonalProviderOverlay", &[json!("account:zai"), json!({"access": {"apiKey": "x"}})]).is_err());
    let dir = d.path().join(".zcode/v2");
    std::fs::write(dir.join("provider_config.json"), r#"{"schemaVersion":9,"config":{}}"#).unwrap();
    let v = s.call("provider-settings", "getView", &[]).unwrap();
    assert!(v["providers"].as_array().unwrap().is_empty());
}

#[test]
fn oauth_flow() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    assert_eq!(s.call("oauth", "getProviders", &[]).unwrap()[0]["id"], "zai");
    assert_eq!(s.call("oauth", "restoreCachedSession", &[]).unwrap(), Value::Null);
    let st = s.call("oauth", "startOAuth", &[json!("zai")]).unwrap();
    let state = st["state"].as_str().unwrap();
    assert!(st["authorizeUrl"].as_str().unwrap().contains(state));
    // wrong state rejected (TS throws "OAuth state 不匹配或已过期")
    assert!(matches!(s.call("oauth", "handleCallback", &[json!("reev://cb?state=bad&code=c0de")]), Err(ServiceError::Ui { code: "reev.error.OAUTH_STATE_MISMATCH", .. })));
    let r = s.call("oauth", "handleCallback", &[json!(format!("reev://cb?state={state}&code=c0de"))]).unwrap();
    assert_eq!(r["provider"], "zai");
    // a late duplicate inside the grace window dedups (TS recentlyCompletedPollingState)
    let dup = s.call("oauth", "handleCallback", &[json!(format!("reev://cb?state={state}&code=c0de"))]).unwrap();
    assert_eq!(dup["kind"], "duplicate");
    assert_eq!(dup["provider"], "zai");
    assert_eq!(s.call("oauth", "getActiveProvider", &[]).unwrap(), "zai");
    assert_eq!(s.call("oauth", "restoreCachedSession", &[]).unwrap()["username"], "ahmed");
    assert_eq!(s.call("credential", "load", &[json!("oauth:zai:access_token")]).unwrap(), "AT");
    s.call("oauth", "refreshToken", &[]).unwrap();
    assert_eq!(s.call("credential", "load", &[json!("oauth:zai:access_token")]).unwrap(), "AT2");
    s.call("oauth", "logout", &[]).unwrap();
    assert_eq!(s.call("oauth", "getActiveProvider", &[]).unwrap(), Value::Null);
    assert_eq!(s.call("credential", "load", &[json!("oauth:zai:access_token")]).unwrap(), Value::Null);
    // tokens never in plaintext on disk
    s.call("oauth", "startOAuth", &[json!("zai")]).unwrap();
    assert!(matches!(s.call("oauth", "startOAuth", &[json!("nope")]), Err(ServiceError::NotFound(_))));
}

#[test]
fn oauth_pending_expires() {
    let d = tempfile::tempdir().unwrap();
    let creds = std::sync::Arc::new(CredentialService::new(d.path().join("c.json"), Cipher::from_secret("k")));
    let o = OAuthService::new(creds, vec![Box::new(Mock)]).with_timeout(std::time::Duration::from_millis(1));
    let st = o.start_oauth("zai").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(10));
    // expired pending flow is cleared and rejected (TS: clearPendingState + "OAuth flow 已过期")
    assert!(matches!(
        o.handle_callback(&format!("x://?state={}&code=c0de", st["state"].as_str().unwrap())),
        Err(ServiceError::Ui { code: "reev.error.OAUTH_FLOW_EXPIRED", .. })
    ));
}

#[test]
fn unknown_channel_and_method() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    assert!(matches!(s.call("nope", "x", &[]), Err(ServiceError::UnknownMethod(_))));
    assert!(matches!(s.call("setting", "nope", &[]), Err(ServiceError::UnknownMethod(_))));
}

#[test]
fn change_events_are_published() {
    use std::sync::{Arc, Mutex};
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    let log: Arc<Mutex<Vec<(String, String, Value)>>> = Default::default();
    let l = log.clone();
    s.set_event_sink(Arc::new(move |c, e, v| l.lock().unwrap().push((c.into(), e.into(), v))));
    s.call("setting", "update", &[json!({"locale": "en-US"})]).unwrap();
    s.call("provider-settings", "createPersonalProvider", &[json!({})]).unwrap();
    s.call("setting", "get", &[]).unwrap(); // reads publish nothing
    let st = s.call("oauth", "startOAuth", &[json!("zai")]).unwrap();
    s.call("oauth", "handleCallback", &[json!(format!("x://?state={}&code=c0de", st["state"].as_str().unwrap()))]).unwrap();
    s.call("oauth", "logout", &[]).unwrap();
    let got: Vec<(String, String)> = log.lock().unwrap().iter().map(|(c, e, _)| (c.clone(), e.clone())).collect();
    assert_eq!(got, vec![
        ("setting".into(), "onDidChange".into()),
        ("provider-settings".into(), "onDidChange".into()),
        ("model-selection".into(), "onDidChange".into()),
        ("oauth".into(), "onDidChangeSession".into()),
        ("oauth".into(), "onDidChangeSession".into()),
    ]);
    assert_eq!(log.lock().unwrap()[0].2["locale"], "en-US");
    assert_eq!(log.lock().unwrap()[3].2, "signed-in");
}

#[test]
fn doctor_reports_health_and_no_secrets() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    s.call("credential", "save", &[json!("oauth:zai"), json!("hunter2-super-secret-token")]).unwrap();
    let v = s.call("doctor", "check", &[]).unwrap();
    assert_eq!(v["ok"], true);
    let names: Vec<&str> = v["services"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(names, vec!["setting", "credential", "provider-settings", "model-selection", "oauth", "gen-ui"]);
    assert_eq!(v["services"][4]["details"]["providerCount"], json!(1));
    // the full payload must never contain saved secret material
    assert!(!serde_json::to_string(&v).unwrap().contains("hunter2-super-secret-token"));
    assert!(matches!(s.call("doctor", "leak", &[]), Err(ServiceError::UnknownMethod(_))));
}

#[test]
fn overlay_without_api_key_keeps_the_stored_key() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    let r = s.call("provider-settings", "createPersonalProvider", &[json!({"providerName": "P", "initialConfig": {"access": {"apiKey": "sk-KEEP", "baseUrl": "https://old"}}})]).unwrap();
    let pid = r["providerId"].as_str().unwrap().to_string();
    let file = d.path().join(".zcode/v2/provider_config.json");
    // endpoint edit, no apiKey: key stays
    let v = s.call("provider-settings", "savePersonalProviderOverlay", &[json!(pid), json!({"access": {"baseUrl": "https://new"}})]).unwrap();
    assert_eq!(v["providers"][0]["config"]["access"]["apiKeySet"], true);
    let t = std::fs::read_to_string(&file).unwrap();
    assert!(t.contains("sk-KEEP") && t.contains("https://new") && !t.contains("https://old"), "{t}");
    // no access object at all: stored access kept
    s.call("provider-settings", "savePersonalProviderOverlay", &[json!(pid), json!({})]).unwrap();
    assert!(std::fs::read_to_string(&file).unwrap().contains("sk-KEEP"));
    // explicit new key replaces
    s.call("provider-settings", "savePersonalProviderOverlay", &[json!(pid), json!({"access": {"apiKey": "sk-NEW", "baseUrl": "https://new"}})]).unwrap();
    let t = std::fs::read_to_string(&file).unwrap();
    assert!(t.contains("sk-NEW") && !t.contains("sk-KEEP"), "{t}");
}

#[test]
fn overlay_save_strips_the_apikeyset_view_marker_and_keeps_the_stored_key() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    let r = s.call("provider-settings", "createPersonalProvider", &[json!({"providerName": "P", "initialConfig": {"access": {"apiKey": "sk-KEEP", "baseUrl": "https://old"}}})]).unwrap();
    let pid = r["providerId"].as_str().unwrap().to_string();
    let file = d.path().join(".zcode/v2/provider_config.json");
    // Dart echoes the getView config back on save: apiKey redacted to the apiKeySet marker
    let view = s.call("provider-settings", "getView", &[]).unwrap();
    let echoed = view["providers"][0]["config"].clone();
    assert_eq!(echoed["access"]["apiKeySet"], json!(true));
    assert!(echoed["access"].get("apiKey").is_none());
    s.call("provider-settings", "savePersonalProviderOverlay", &[json!(pid), echoed]).unwrap();
    let t = std::fs::read_to_string(&file).unwrap();
    assert!(t.contains("sk-KEEP"), "{t}");
    assert!(!t.contains("apiKeySet"), "{t}");
}

#[test]
fn overlay_empty_string_api_key_clears_the_stored_key() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    let r = s.call("provider-settings", "createPersonalProvider", &[json!({"providerName": "P", "initialConfig": {"access": {"apiKey": "sk-KEEP", "baseUrl": "https://old"}}})]).unwrap();
    let pid = r["providerId"].as_str().unwrap().to_string();
    let file = d.path().join(".zcode/v2/provider_config.json");
    // explicit empty string clears the stored key
    let v = s.call("provider-settings", "savePersonalProviderOverlay", &[json!(pid), json!({"access": {"apiKey": ""}})]).unwrap();
    assert_eq!(v["providers"][0]["config"]["access"]["apiKeySet"], json!(false));
    let t = std::fs::read_to_string(&file).unwrap();
    assert!(!t.contains("sk-KEEP"), "{t}");
    // a later endpoint edit with no apiKey must NOT resurrect anything (nothing stored)
    s.call("provider-settings", "savePersonalProviderOverlay", &[json!(pid), json!({"access": {"baseUrl": "https://new"}})]).unwrap();
    assert!(!std::fs::read_to_string(&file).unwrap().contains("sk-KEEP"));
}

#[test]
fn provider_settings_blank_name_and_probes() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    // Shell Save sends {"providerName": ""} when the field is left blank: not an error (TS parity),
    // the label falls back to the template id / "new-provider".
    let r = s.call("provider-settings", "createPersonalProvider", &[json!({"providerName": "  ", "initialConfig": {}})]).unwrap();
    let pid = r["providerId"].as_str().unwrap().to_string();
    assert_eq!(r["view"]["providers"][0]["providerName"], json!("new-provider"));
    let r = s.call("provider-settings", "createPersonalProvider", &[json!({"templateId": "openai", "initialConfig": {}})]).unwrap();
    assert_eq!(r["view"]["providers"][1]["providerName"], json!("openai"));
    // discoverModels / testModelConnectivity are read-only probes: failures come back in the
    // {success:false,error:{message}} envelope, never as proto errors, and publish no onDidChange.
    let v = s.call("provider-settings", "discoverModels", &[json!(pid)]).unwrap();
    assert_eq!(v["success"], json!(false)); // no baseUrl saved
    assert!(v["error"]["message"].as_str().unwrap().contains("baseUrl"));
    let v = s.call("provider-settings", "discoverModels", &[json!("nope")]).unwrap();
    assert_eq!(v["success"], json!(false));
    assert!(v["error"]["message"].as_str().unwrap().contains("not found"));
    assert!(s.call("provider-settings", "testModelConnectivity", &[json!(pid)]).is_err()); // missing modelId arg
    let v = s.call("provider-settings", "testModelConnectivity", &[json!("nope"), json!("m")]).unwrap();
    assert_eq!(v["success"], json!(false));
}

#[test]
fn provider_settings_group_strip_and_name_uniqueness() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    let r = s.call("provider-settings", "createPersonalProvider", &[json!({"providerName": "Alpha", "initialConfig": {}})]).unwrap();
    let pa = r["providerId"].as_str().unwrap().to_string();
    let r = s.call("provider-settings", "createPersonalProvider", &[json!({"providerName": "Beta", "initialConfig": {}})]).unwrap();
    let pb = r["providerId"].as_str().unwrap().to_string();
    // Reference savePersonalProviderOverlay forces the standard-personal group; the port strips any
    // other group instead of throwing (the settings view round-trips the whole config), so a crafted
    // family group can never be stored and jump the family block in the directory order.
    let v = s.call("provider-settings", "savePersonalProviderOverlay", &[json!(pa), json!({"group": "zai-family", "personalModelIds": ["m1"]})]).unwrap();
    assert!(v["providers"][0]["config"].get("group").is_none(), "group stripped: {}", v["providers"][0]["config"]);
    let v = s.call("provider-settings", "savePersonalProviderOverlay", &[json!(pa), json!({"group": "standard-personal"})]).unwrap();
    assert_eq!(v["providers"][0]["config"]["group"], json!("standard-personal"));
    // assertProviderLabelMutationIsUnique: case-insensitive, trimmed; blank clears the override.
    let e = s.call("provider-settings", "savePersonalProviderOverlay", &[json!(pb), json!({}), json!({"providerName": "  alpha  "})]).unwrap_err();
    assert!(format!("{e:?}").to_lowercase().contains("provider name already exists"), "{e:?}");
    let v = s.call("provider-settings", "savePersonalProviderOverlay", &[json!(pb), json!({}), json!({"providerName": " Gamma "})]).unwrap();
    assert_eq!(v["providers"][1]["providerName"], json!("Gamma"));
    let v = s.call("provider-settings", "savePersonalProviderOverlay", &[json!(pb), json!({}), json!({"providerName": "   "})]).unwrap();
    assert_eq!(v["providers"][1]["providerName"], serde_json::Value::Null);
}

#[test]
fn model_selection_view_merges_entitled_account_providers_first() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    s.set_account_models(std::sync::Arc::new(|| {
        vec![json!({"providerId": "account:chatgpt-plan", "providerName": "ChatGPT plan",
                    "models": [{"modelId": "gpt-5-codex", "enabled": true, "manual": false, "config": null},
                               {"modelId": "gpt-5", "enabled": true, "manual": false, "config": null}]})]
    }));
    let r = s.call("provider-settings", "createPersonalProvider", &[json!({"providerName": "Mine", "initialConfig": {}})]).unwrap();
    let pid = r["providerId"].as_str().unwrap().to_string();
    s.call("provider-settings", "addPersonalModel", &[json!(pid), json!("glm-5"), json!({})]).unwrap();
    let v = s.call("model-selection", "getView", &[]).unwrap();
    let ids: Vec<&str> = v["providers"].as_array().unwrap().iter().filter_map(|p| p["providerId"].as_str()).collect();
    assert_eq!(ids, ["account:chatgpt-plan", pid.as_str()], "account providers first, then personal");
    assert_eq!(v["providers"][0]["models"][0]["modelId"], json!("gpt-5-codex"));
    // the account default round-trips through the Doc
    s.call("model-selection", "setDefault", &[json!({"providerId": "account:chatgpt-plan", "modelId": "gpt-5-codex"})]).unwrap();
    let v = s.call("model-selection", "getView", &[]).unwrap();
    assert_eq!(v["defaultModelSelection"], json!({"providerId": "account:chatgpt-plan", "modelId": "gpt-5-codex"}));
    // no duplicate when the hook re-lists an id already present
    let v = s.call("model-selection", "getView", &[]).unwrap();
    assert_eq!(v["providers"].as_array().unwrap().len(), 2);
}

#[test]
fn set_personal_model_config_and_provider_enabled() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    let r = s.call("provider-settings", "createPersonalProvider", &[json!({"providerName": "Mine", "initialConfig": {}})]).unwrap();
    let pid = r["providerId"].as_str().unwrap().to_string();
    s.call("provider-settings", "addPersonalModel", &[json!(pid), json!("glm-5"), json!({})]).unwrap();
    // metadata patch merges; null deletes; unknown keys are rejected loudly
    let v = s.call("provider-settings", "setPersonalModelConfig", &[json!(pid), json!("glm-5"), json!({"displayName": "GLM Five", "contextWindow": 200000, "maxOutputTokens": 8192, "inputModalities": ["text","image","pdf"], "reasoningLevels": ["low","high"], "reasoningMapping": "low=minimal"})]).unwrap();
    let m = &v["providers"][0]["models"][0];
    // the view emits the reference nested ModelConfigObject shape (flat at rest, nested on read)
    assert_eq!(m["config"]["properties"]["displayName"], json!("GLM Five"));
    assert_eq!(m["config"]["properties"]["contextWindow"], json!(200000));
    assert_eq!(m["config"]["properties"]["inputFormat"], json!({"supportsText":true,"supportsImage":true,"supportsVideo":false,"supportsAudio":false,"supportsPdf":true}));
    assert_eq!(m["config"]["optionSpecs"]["maxOutputTokens"], json!({"max": 8192}));
    assert_eq!(m["config"]["optionSpecs"]["reasoningLevel"], json!({"values": ["low","high"], "map": "low=minimal"}));
    println!("GETVIEW_SAMPLE {}", serde_json::to_string_pretty(&v).unwrap());
    let v = s.call("provider-settings", "setPersonalModelConfig", &[json!(pid), json!("glm-5"), json!({"displayName": null})]).unwrap();
    assert!(v["providers"][0]["models"][0]["config"]["properties"].get("displayName").is_none());
    assert!(s.call("provider-settings", "setPersonalModelConfig", &[json!(pid), json!("glm-5"), json!({"typo": 1})]).is_err());
    assert!(s.call("provider-settings", "setPersonalModelConfig", &[json!("nope"), json!("glm-5"), json!({})]).is_err());
    // provider-level enable switch
    let v = s.call("provider-settings", "setPersonalProviderEnabled", &[json!(pid), json!(false)]).unwrap();
    assert_eq!(v["providers"][0]["enabled"], json!(false));
    let v = s.call("model-selection", "getView", &[]).unwrap();
    assert!(v["providers"].as_array().unwrap().is_empty(), "a disabled provider leaves the picker");
    s.call("provider-settings", "setPersonalProviderEnabled", &[json!(pid), json!(true)]).unwrap();
    let v = s.call("model-selection", "getView", &[]).unwrap();
    assert_eq!(v["providers"].as_array().unwrap().len(), 1);
}

#[test]
fn db_profile_save_get_secret_never_echoed() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    let v = s.call("db-profile", "get", &[]).unwrap();
    assert!(v["profile"].is_null());
    assert_eq!(v["availability"], json!({"profileFile": false, "secretReady": false, "available": false, "visible": cfg!(target_os = "android")}));
    let v = s
        .call(
            "db-profile",
            "save",
            &[json!({"engine":"mssql","host":"db.example.local","port":1433,"username":"sa","password":"p@ss w0rd","database":"HR","encrypt":true,"systemPrompt":"أجب بالعربية"})],
        )
        .unwrap();
    assert_eq!(v["profile"]["host"], json!("db.example.local"));
    assert_eq!(v["profile"]["applicationName"], json!("Reev 2P Mode"));
    assert_eq!(v["systemPrompt"], json!("أجب بالعربية"));
    assert_eq!(v["availability"]["available"], json!(true));
    // the password never appears in any view or in the public profile file
    let raw = serde_json::to_string(&v).unwrap();
    assert!(!raw.contains("p@ss"), "bundle leaked the password");
    let on_disk = std::fs::read_to_string(d.path().join(".zcode/v2/db-profile.json")).unwrap();
    assert!(!on_disk.contains("p@ss"), "profile file leaked the password");
    // The plaintext secret file is gone by design: the password goes to the encrypted credential
    // store and a legacy plaintext copy is removed after a successful write. Asserting its absence
    // is what this test's name asks for; asserting its presence is the old design.
    assert!(!d.path().join(".zcode/v2/db-secret").exists(), "a plaintext db-secret file was written");
    // a save with no password keeps the stored secret
    let v = s
        .call("db-profile", "save", &[json!({"engine":"mssql","host":"db2.example.local","port":1434,"username":"sa","database":"HR","encrypt":false})])
        .unwrap();
    assert_eq!(v["profile"]["host"], json!("db2.example.local"));
    assert_eq!(v["availability"]["available"], json!(true), "blank password must keep the secret");
    // validation: unknown key, bad engine, missing fields
    assert!(s.call("db-profile", "save", &[json!({"engine":"mssql","host":"h","port":1,"username":"u","database":"d","encrypt":true,"typo":1})]).is_err());
    assert!(s.call("db-profile", "save", &[json!({"engine":"postgres","host":"h","port":1,"username":"u","database":"d","encrypt":true})]).is_err());
    assert!(s.call("db-profile", "save", &[json!({"engine":"mssql","host":"","port":1433,"username":"u","database":"d","encrypt":true})]).is_err());
}

#[test]
fn db_profile_clear_and_test_connection_failure() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    // test with no profile: db_profile_missing
    assert!(s.call("db-profile", "test", &[]).is_err());
    s.call(
        "db-profile",
        "save",
        &[json!({"engine":"mssql","host":"127.0.0.1","port":1,"username":"sa","password":"x","database":"HR","encrypt":false})],
    )
    .unwrap();
    // nothing listens on port 1: fast, honest connection_failed, persisted as lastTest
    let v = s.call("db-profile", "test", &[]).unwrap();
    assert_eq!(v["ok"], json!(false));
    let err = v["error"].as_str().unwrap().to_string();
    assert!(err.starts_with("connection_failed") || err.starts_with("query_timeout"), "unexpected error: {err}");
    let persisted = s.call("db-profile", "get", &[]).unwrap();
    assert_eq!(persisted["lastTest"]["ok"], json!(false));
    assert!(persisted["lastTest"]["at"].as_str().unwrap().ends_with('Z'));
    // clear removes profile, secret, prompt and status
    s.call("db-profile", "clear", &[]).unwrap();
    let v = s.call("db-profile", "get", &[]).unwrap();
    assert!(v["profile"].is_null());
    assert!(v["lastTest"].is_null());
    assert_eq!(v["availability"]["available"], json!(false));
    assert!(std::fs::metadata(d.path().join(".zcode/v2/db-secret")).is_err());
}

#[test]
fn a_typed_draft_is_what_the_test_button_probes() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    let created = s.call("provider-settings", "createPersonalProvider", &[json!({"providerName": "P", "initialConfig": {"api": {"type": "openai-chat-completions", "baseUrl": "http://127.0.0.1:1/v1"}, "access": {"apiKey": "sk-stored"}}})]).unwrap();
    let pid = created["providerId"].as_str().unwrap_or_else(|| panic!("no provider id in {created}")).to_string();
    // No draft: the stored copy is probed (and fails on the dead port, not on "not found").
    let v = s.call("provider-settings", "testModelConnectivity", &[json!(pid), json!("m-1")]).unwrap();
    assert_eq!(v["success"], json!(false));
    let stored = v["error"]["message"].as_str().unwrap().to_string();
    assert!(stored.contains("127.0.0.1:1") && !stored.contains("not found"), "{stored}");
    // A draft is what is on screen: its baseUrl/key are probed instead of the stored ones.
    let v = s.call("provider-settings", "testModelConnectivity", &[json!(pid), json!("m-1"), json!({"baseUrl": "http://127.0.0.1:2/v1", "apiFormat": "openai-chat-completions", "apiKey": "sk-typed"})]).unwrap();
    assert_eq!(v["success"], json!(false));
    let drafted = v["error"]["message"].as_str().unwrap().to_string();
    assert!(drafted.contains("127.0.0.1:2"), "the draft's baseUrl was probed, not the stored one: {drafted}");
    // An unsaved provider with a draft is testable; without one it is the old "not found" answer.
    let v = s.call("provider-settings", "testModelConnectivity", &[json!("custom-x"), json!("m-1"), json!({"baseUrl": "http://127.0.0.1:3/v1", "apiFormat": "openai-chat-completions", "apiKey": "sk-typed"})]).unwrap();
    assert_eq!(v["success"], json!(false));
    let unsaved = v["error"]["message"].as_str().unwrap().to_string();
    assert!(unsaved.contains("127.0.0.1:3") && !unsaved.contains("not found"), "an unsaved provider is testable through its draft: {unsaved}");
    let v = s.call("provider-settings", "testModelConnectivity", &[json!("custom-x"), json!("m-1")]).unwrap();
    assert!(v["error"]["message"].as_str().unwrap().contains("not found and no draft baseUrl"), "{v}");
}

#[test]
fn the_test_button_answers_for_a_signed_in_account() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    // No hook: an account provider has no personal row, so the old answer is "not found".
    let v = s.call("provider-settings", "testModelConnectivity", &[json!("account:chatgpt-plan"), json!("gpt-5.5")]).unwrap();
    assert!(v["error"]["message"].as_str().unwrap().contains("not found"), "{v}");
    // With the device hook the account answers: listed -> success, unlisted -> a real reason.
    s.set_account_test(std::sync::Arc::new(|pid: &str, mid: &str| {
        (pid == "account:chatgpt-plan").then(|| {
            if mid == "gpt-5.5" { json!({"success": true}) } else { json!({"success": false, "error": {"message": format!("chatgpt: the account does not offer {mid}")}}) }
        })
    }));
    let v = s.call("provider-settings", "testModelConnectivity", &[json!("account:chatgpt-plan"), json!("gpt-5.5")]).unwrap();
    assert_eq!(v["success"], json!(true), "{v}");
    let v = s.call("provider-settings", "testModelConnectivity", &[json!("account:chatgpt-plan"), json!("nope")]).unwrap();
    assert_eq!(v["success"], json!(false));
    assert!(v["error"]["message"].as_str().unwrap().contains("does not offer nope"), "{v}");
}

#[test]
fn a_signed_in_account_gets_a_settings_row_with_state_and_usage() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    // Signed out: the device hook lists no entitled account, so the settings view has no account row.
    assert!(s.call("provider-settings", "getView", &[]).unwrap()["providers"].as_array().unwrap().is_empty());
    s.set_account_models(std::sync::Arc::new(|| vec![json!({
        "providerId": "account:chatgpt-plan", "providerName": "ChatGPT plan",
        "models": [{"modelId": "gpt-5.5", "enabled": true, "manual": false, "config": null}]
    })]));
    s.set_account_state(std::sync::Arc::new(|| vec![json!({
        "providerId": "account:chatgpt-plan",
        "access": {"type": "chatgpt-account", "accountType": "chatgpt"},
        "account": {"signedIn": true, "email": "a@b.c", "planUsageGranted": true,
                    "usage": {"success": true, "plan": "plus", "quotas": {"session": {"usedPercent": 40.0, "remainingPercent": 60.0, "resetAt": "2026-12-05T12:00:00Z"}}}}
    })]));
    // A personal provider so ordering is visible: account rows come first.
    s.call("provider-settings", "createPersonalProvider", &[json!({"providerName": "Mine", "initialConfig": {}})]).unwrap();
    // The model editor's per-model config for an account model lands on the account row.
    s.call("provider-settings", "setPersonalModelConfig", &[json!("account:chatgpt-plan"), json!("gpt-5.5"), json!({"reasoningLevels": ["low", "high"]})]).unwrap();
    let v = s.call("provider-settings", "getView", &[]).unwrap();
    let rows = v["providers"].as_array().unwrap();
    assert_eq!(rows[0]["providerId"], json!("account:chatgpt-plan"), "account row first: {v}");
    assert_eq!(rows[0]["config"]["access"]["type"], json!("chatgpt-account"), "the card can tell it is an account, not an API key");
    assert_eq!(rows[0]["account"]["email"], json!("a@b.c"));
    assert_eq!(rows[0]["account"]["usage"]["quotas"]["session"]["remainingPercent"], json!(60.0), "cached usage rides the row");
    assert_eq!(rows[0]["models"][0]["modelId"], json!("gpt-5.5"));
    assert_eq!(rows[0]["models"][0]["config"]["optionSpecs"]["reasoningLevel"]["values"], json!(["low", "high"]), "model editor config reaches the account row");
    assert_eq!(rows[1]["providerName"], json!("Mine"), "personal providers keep their place after the account");
    // Signed out: no account row, personal providers untouched.
    s.set_account_models(std::sync::Arc::new(Vec::new));
    s.set_account_state(std::sync::Arc::new(Vec::new));
    let v = s.call("provider-settings", "getView", &[]).unwrap();
    assert_eq!(v["providers"].as_array().unwrap().len(), 1, "{v}");
}

#[test]
fn account_provider_discover_uses_the_device_hook() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    // no hook: an unknown account id is the usual "not found" envelope
    assert_eq!(s.call("provider-settings", "discoverModels", &[json!("account:chatgpt-plan")]).unwrap()["success"], json!(false));
    s.set_account_discover(std::sync::Arc::new(|pid: &str| (pid == "account:chatgpt-plan").then(|| json!({"success": true, "models": [{"id": "gpt-x", "name": "GPT X"}]}))));
    let v = s.call("provider-settings", "discoverModels", &[json!("account:chatgpt-plan")]).unwrap();
    assert_eq!((v["success"].clone(), v["models"][0]["id"].clone()), (json!(true), json!("gpt-x")));
    // other ids still take the personal-provider path
    assert_eq!(s.call("provider-settings", "discoverModels", &[json!("custom-x")]).unwrap()["success"], json!(false));
}

#[test]
fn model_config_keys_whitelist_and_new_flags() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    let r = s.call("provider-settings", "createPersonalProvider", &[json!({"providerName": "P", "initialConfig": {"access": {"apiKey": "sk-X", "baseUrl": "https://x"}}})]).unwrap();
    let pid = r["providerId"].as_str().unwrap().to_string();
    s.call("provider-settings", "addPersonalModel", &[json!(pid), json!("m1"), json!({"enabled": true})]).unwrap();

    // The three supports* flags and useRecommendedConfig are accepted (they were rejected before).
    s.call("provider-settings", "setPersonalModelConfig", &[json!(pid), json!("m1"), json!({
        "supportsJsonSchemaOutput": true, "supportsNativeWebSearch": true,
        "supportsMidConversationSystem": false, "useRecommendedConfig": true
    })]).unwrap();
    let v = s.call("provider-settings", "getView", &[]).unwrap();
    let props = &v["providers"][0]["models"][0]["config"]["properties"];
    assert_eq!(props["supportsJsonSchemaOutput"], true);
    assert_eq!(props["supportsNativeWebSearch"], true);
    assert_eq!(props["supportsMidConversationSystem"], false);
    // useRecommendedConfig is a rule flag, not a model property, so it never leaks into config.
    assert!(v["providers"][0]["models"][0]["config"].get("useRecommendedConfig").is_none());

    // A null key clears the stored override, which is what the editor sends with the switch on.
    s.call("provider-settings", "setPersonalModelConfig", &[json!(pid), json!("m1"), json!({"contextWindow": 200000})]).unwrap();
    s.call("provider-settings", "setPersonalModelConfig", &[json!(pid), json!("m1"), json!({"contextWindow": null})]).unwrap();
    let v = s.call("provider-settings", "getView", &[]).unwrap();
    assert!(v["providers"][0]["models"][0]["config"]["properties"].get("contextWindow").is_none());

    // Unknown keys stay loud on both write paths.
    assert!(matches!(s.call("provider-settings", "setPersonalModelConfig", &[json!(pid), json!("m1"), json!({"contxtWindow": 1})]), Err(ServiceError::Invalid(_))));
    assert!(matches!(s.call("provider-settings", "addPersonalModel", &[json!(pid), json!("m2"), json!({"contxtWindow": 1})]), Err(ServiceError::Invalid(_))));
    // A non-boolean switch is rejected too.
    assert!(matches!(s.call("provider-settings", "setPersonalModelConfig", &[json!(pid), json!("m1"), json!({"useRecommendedConfig": "yes"})]), Err(ServiceError::Invalid(_))));
    // The add path accepts the same keys, and an empty config stays valid.
    s.call("provider-settings", "addPersonalModel", &[json!(pid), json!("m3"), json!({})]).unwrap();
    s.call("provider-settings", "addPersonalModel", &[json!(pid), json!("m4"), json!({"useRecommendedConfig": true, "contextWindow": 1000})]).unwrap();
}

/// The dispatch table is what the registry parity test walks, so it has to describe the real
/// dispatch or that test goes vacuous. Every listed method must answer something other than
/// "unknown method"; nothing here mutates anything outside this test's temp dir.
#[test]
fn dispatch_channels_table_matches_the_dispatch() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    for (ch, methods) in reev_services::rpc::DISPATCH_CHANNELS {
        for m in methods.iter() {
            let r = s.call(ch, m, &[]);
            let unknown = matches!(&r, Err(ServiceError::UnknownMethod(msg)) if msg == &format!("{ch}.{m}"));
            assert!(!unknown, "{ch}/{m} is in DISPATCH_CHANNELS but the service does not dispatch it");
        }
    }
}

#[test]
fn an_entitled_account_with_an_empty_catalog_keeps_its_settings_row_but_stays_out_of_the_picker() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    s.set_account_models(std::sync::Arc::new(|| {
        vec![json!({"providerId": "account:chatgpt-plan", "providerName": "ChatGPT plan", "models": [],
                    "discovery": {"state": "failed", "code": "http_403", "message": "ChatGPT refused to list its models."}})]
    }));
    // the settings row exists and says why the list is empty
    let v = s.call("provider-settings", "getView", &[]).unwrap();
    let row = v["providers"].as_array().unwrap().iter().find(|p| p["providerId"] == "account:chatgpt-plan").expect("the account keeps its row");
    assert_eq!(row["models"], json!([]));
    assert_eq!(row["config"]["discovery"]["code"], json!("http_403"), "provider-level discovery next to access, mirroring the rule");
    assert_eq!(row["config"]["access"]["type"], json!("account"));
    // the picker stays honest: nothing to pick, no entry
    let v = s.call("model-selection", "getView", &[]).unwrap();
    assert!(v["providers"].as_array().unwrap().iter().all(|p| p["providerId"] != "account:chatgpt-plan"), "an empty catalog is not pickable");
}

#[test]
fn smart_configuration_answers_the_baseline_and_the_switch_decides_what_wins() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    // A template provider, so the model is one the provider offers rather than one added by hand: a
    // hand-added model has no recommendation to follow and is covered at the end.
    let created = s.call("provider-settings", "createPersonalProvider", &[json!({"providerName": "P", "templateId": "zai-api", "initialConfig": {"access": {"apiKey": "sk-stored"}}})]).unwrap();
    let pid = created["providerId"].as_str().unwrap_or_else(|| panic!("no provider id in {created}")).to_string();
    // The device hook supplies the recommendation; the engine itself lives in reev-agent-models.
    {
        let pid = pid.clone();
        s.set_model_inherited(std::sync::Arc::new(move |p: &str, _m: &str, _api: &str, _base: &str, _t: Option<&str>| {
            (p == pid).then(|| json!({"properties": {"contextWindow": 200000}, "optionSpecs": {"maxOutputTokens": {"max": 8192}}}))
        }));
    }
    // Switch on (absent means on): the recommendation is the baseline, so a field the user never set
    // comes from it.
    let v = s.call("provider-settings", "resolveModelConfig", &[json!(pid), json!("GLM-5.3")]).unwrap();
    assert_eq!(v["useRecommendedConfig"], json!(true), "{v}");
    assert_eq!(v["inheritedConfig"]["properties"]["contextWindow"], json!(200000), "{v}");
    assert_eq!(v["config"]["properties"]["contextWindow"], json!(200000), "{v}");
    assert_eq!(v["config"]["optionSpecs"]["maxOutputTokens"]["max"], json!(8192), "{v}");
    // Same model, switch off, one field set by hand: the override is the whole config and the field he
    // never touched is not filled from the recommendation any more. That difference is the flag.
    s.call("provider-settings", "setPersonalModelConfig", &[json!(pid), json!("GLM-5.3"), json!({"useRecommendedConfig": false, "contextWindow": 4096})]).unwrap();
    let v = s.call("provider-settings", "resolveModelConfig", &[json!(pid), json!("GLM-5.3")]).unwrap();
    assert_eq!(v["useRecommendedConfig"], json!(false), "{v}");
    assert!(v["inheritedConfig"].is_object(), "the baseline stays the recommendation; the switch decides whether it is applied: {v}");
    assert_eq!(v["config"]["properties"]["contextWindow"], json!(4096), "the override wins: {v}");
    assert!(v["config"]["optionSpecs"].get("maxOutputTokens").is_none(), "with the switch off nothing is filled from the recommendation: {v}");
    // The settings view carries both fields on every model row, because the editor cannot show what it
    // is not given: the baseline (object or null) and the flag. A model added by hand reports false.
    s.call("provider-settings", "addPersonalModel", &[json!(pid), json!("m-1"), json!({"enabled": true})]).unwrap();
    let view = s.call("provider-settings", "getView", &[]).unwrap();
    let row = view["providers"][0]["models"].as_array().unwrap().iter().find(|m| m["modelId"] == json!("m-1")).cloned().unwrap_or_else(|| panic!("no m-1 row in {view}"));
    assert_eq!(row["useRecommendedConfig"], json!(false), "{view}");
    assert!(row["inheritedConfig"].is_object(), "{view}");
}

#[test]
fn an_account_provider_model_resolves_its_baseline_from_the_provider_identity() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d);
    // A sign-in account provider has no row in the personal document, so its entry is what the settings
    // view turns into a row, and the settings service reads a model's identity (`config.api.type` and
    // `baseUrl`) off that row. The entry has to carry the provider's api or the identity is empty.
    s.set_account_models(std::sync::Arc::new(|| {
        vec![json!({"providerId": "account:zai-individual-coding-plan", "providerName": "Z.ai GLM",
                    "config": {"api": {"type": "anthropic-messages", "baseUrl": "https://api.z.ai/api/anthropic"}},
                    "models": [{"modelId": "GLM-5.3", "enabled": true, "manual": false, "config": null}]})]
    }));
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    {
        let seen = seen.clone();
        s.set_model_inherited(std::sync::Arc::new(move |p: &str, m: &str, api: &str, base: &str, _t: Option<&str>| {
            seen.lock().unwrap().push(format!("{p}|{m}|{api}|{base}"));
            (api == "anthropic-messages" && !base.is_empty())
                .then(|| json!({"properties": {"contextWindow": 1000000}}))
        }));
    }
    let v = s.call("provider-settings", "resolveModelConfig", &[json!("account:zai-individual-coding-plan"), json!("GLM-5.3")]).unwrap();
    assert_eq!(
        *seen.lock().unwrap(),
        vec!["account:zai-individual-coding-plan|GLM-5.3|anthropic-messages|https://api.z.ai/api/anthropic".to_string()],
        "the account row carries its api, not an empty identity: {v}"
    );
    assert!(v["inheritedConfig"].is_object(), "an account provider's model has a baseline like a personal one: {v}");
    assert_eq!(v["config"]["properties"]["contextWindow"], json!(1000000), "and the switch applies it: {v}");
    // The settings view carries the same baseline on the account's model row.
    let view = s.call("provider-settings", "getView", &[]).unwrap();
    let row = view["providers"].as_array().unwrap().iter()
        .find(|p| p["providerId"] == "account:zai-individual-coding-plan")
        .expect("the account keeps its row");
    assert!(row["models"][0]["inheritedConfig"].is_object(), "the settings row carries it too: {view}");
}
