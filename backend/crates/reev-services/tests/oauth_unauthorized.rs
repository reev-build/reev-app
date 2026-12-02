//! Ports of oauthUnauthorizedRequest / oauthUnauthorizedLogout / oauthSessionEvents tests.
use reev_services::cipher::Cipher;
use reev_services::credential::CredentialService;
use reev_services::oauth::{OAuthProviderAdapter, OAuthService, TokenSet};
use reev_services::oauth_unauthorized::*;
use reev_services::ServiceResult;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

struct Mock(&'static str);
impl OAuthProviderAdapter for Mock {
    fn id(&self) -> &str { self.0 }
    fn label(&self) -> &str { self.0 }
    fn authorize_url(&self, s: &str) -> String { format!("https://a.example/?state={s}") }
    fn exchange_code(&self, _c: &str) -> ServiceResult<(TokenSet, Value)> {
        Ok((TokenSet { access_token: "AT".into(), refresh_token: None, zcode_jwt_token: Some("JWT".into()) }, json!({"id":"u1","username":"a","displayName":"A"})))
    }
    fn refresh(&self, _r: &str) -> ServiceResult<TokenSet> { Ok(TokenSet { access_token: "AT2".into(), refresh_token: None, zcode_jwt_token: None }) }
}

fn setup(d: &tempfile::TempDir) -> (Arc<CredentialService>, OAuthService) {
    let c = Arc::new(CredentialService::new(d.path().join("c.json"), Cipher::from_secret("k")));
    (c.clone(), OAuthService::new(c, vec![Box::new(Mock("zai")), Box::new(Mock("bigmodel"))]))
}
fn env() -> HashMap<String, String> { HashMap::new() }
fn signed_in(c: &CredentialService, p: &str) {
    c.save("oauth:active_provider", p).unwrap();
    c.save(&format!("oauth:{p}:access_token"), "BIZ").unwrap();
    c.save(&format!("oauth:{p}:user_info"), r#"{"id":"acct-1"}"#).unwrap();
    c.save("zcodejwttoken", "JWT").unwrap();
}
fn login(o: &OAuthService, p: &str) {
    let st = o.start_oauth(p).unwrap();
    let state = st["state"].as_str().unwrap().to_string();
    o.handle_callback(&format!("x://?state={state}&code=c")).unwrap();
}

#[test]
fn business_request_classification() {
    let e = env();
    assert!(is_oauth_business_request("https://bigmodel.cn/api/biz/customer/getCustomerInfo", Some("bigmodel"), &e));
    assert!(is_oauth_business_request("https://bigmodel.cn/api/pay/x", Some("bigmodel"), &e));
    assert!(is_oauth_business_request("https://api.z.ai/api/biz/x", Some("zai"), &e));
    assert!(!is_oauth_business_request("https://api.z.ai/api/biz/x", Some("bigmodel"), &e));
    assert!(!is_oauth_business_request("https://evil.example/api/biz/x", Some("zai"), &e));
    assert!(!is_oauth_business_request("ftp://api.z.ai/api/biz/x", Some("zai"), &e));
    assert!(!is_oauth_business_request("not a url", Some("zai"), &e));
    assert!(!is_oauth_business_request("https://api.z.ai/api/biz/x", None, &e));
    assert!(!is_oauth_business_request("https://api.z.ai/api/biz/x", Some("other"), &e));
    assert!(is_oauth_business_request("https://chat.z.ai/api/oauth/userinfo", Some("zai"), &e));
    assert!(!is_oauth_business_request("https://chat.z.ai/api/oauth/userinfo/extra", Some("zai"), &e));
}

#[test]
fn current_credential_request() {
    let d = tempfile::tempdir().unwrap();
    let (c, _o) = setup(&d);
    signed_in(&c, "zai");
    let e = env();
    // login JWT
    assert!(is_current_oauth_credential_request("https://x.example/a", Some("Bearer JWT"), &c, &e));
    assert!(!is_current_oauth_credential_request("https://x.example/a", Some("Bearer OLD"), &c, &e));
    assert!(!is_current_oauth_credential_request("https://x.example/a", None, &c, &e));
    assert!(!is_current_oauth_credential_request("https://x.example/a", Some("  "), &c, &e));
    // business token, bare and Bearer
    assert!(is_current_oauth_credential_request("https://api.z.ai/api/biz/x", Some("BIZ"), &c, &e));
    assert!(is_current_oauth_credential_request("https://api.z.ai/api/biz/x", Some("Bearer BIZ"), &c, &e));
    assert!(!is_current_oauth_credential_request("https://api.z.ai/api/biz/x", Some("Bearer OTHER"), &c, &e));
    // business token on a non-business url is not a credential request
    assert!(!is_current_oauth_credential_request("https://x.example/a", Some("BIZ"), &c, &e));
}

#[test]
fn validation_request_material() {
    let d = tempfile::tempdir().unwrap();
    let (c, _o) = setup(&d);
    signed_in(&c, "bigmodel");
    let e = env();
    let r = resolve_oauth_business_credential_validation_request("https://bigmodel.cn/api/pay/z", Some("Bearer BIZ"), &c, &e).unwrap();
    assert_eq!(r.url, "https://bigmodel.cn/api/biz/customer/getCustomerInfo");
    assert_eq!(r.authorization, "BIZ");
    assert!(r.empty_body_means_invalid);
    assert!(resolve_oauth_business_credential_validation_request("https://bigmodel.cn/api/pay/z", Some("Bearer NOPE"), &c, &e).is_none());
    signed_in(&c, "zai");
    c.delete("oauth:bigmodel:access_token").unwrap();
    let r = resolve_oauth_business_credential_validation_request("https://api.z.ai/api/biz/z", Some("BIZ"), &c, &e).unwrap();
    assert_eq!(r.url, "https://api.z.ai/api/biz/customer/getCustomerInfo");
    assert!(!r.empty_body_means_invalid);
}

#[test]
fn unauthorized_logout_only_for_current_credential() {
    let d = tempfile::tempdir().unwrap();
    let (c, o) = setup(&d);
    let events = Arc::new(Mutex::new(Vec::<String>::new()));
    let ev = events.clone();
    o.on_did_change_session(Arc::new(move |s| ev.lock().unwrap().push(s.to_string())));
    let notified = Arc::new(Mutex::new(Vec::<(String, Option<String>)>::new()));
    let n = notified.clone();
    o.set_provider_logout(Arc::new(move |p, id| { n.lock().unwrap().push((p.to_string(), id.map(|s| s.to_string()))); Ok(()) }));
    signed_in(&c, "zai");
    // stale / unrelated credential: nothing cleared, nothing fired
    assert!(!o.logout_if_current_credential_request("https://x.example/a", Some("Bearer STALE")).unwrap());
    assert_eq!(o.get_active_provider().unwrap().as_deref(), Some("zai"));
    assert!(events.lock().unwrap().is_empty());
    // current JWT: single cleanup + single notify
    assert!(o.logout_if_current_credential_request("https://x.example/a", Some("Bearer JWT")).unwrap());
    assert!(o.get_active_provider().unwrap().is_none());
    assert!(c.load("oauth:zai:access_token").unwrap().is_none());
    assert!(c.load("zcodejwttoken").unwrap().is_none());
    assert_eq!(*events.lock().unwrap(), vec!["signed-out"]);
    assert_eq!(*notified.lock().unwrap(), vec![("zai".to_string(), Some("acct-1".to_string()))]);
    // a second 401 for the same (now cleared) credential is a no-op
    assert!(!o.logout_if_current_credential_request("https://x.example/a", Some("Bearer JWT")).unwrap());
    assert_eq!(events.lock().unwrap().len(), 1);
    assert_eq!(notified.lock().unwrap().len(), 1);
}

#[test]
fn unauthorized_logout_does_not_clear_new_session() {
    let d = tempfile::tempdir().unwrap();
    let (c, o) = setup(&d);
    login(&o, "zai");
    assert_eq!(c.load("zcodejwttoken").unwrap().as_deref(), Some("JWT"));
    // a re-login commits a different JWT; the old one's 401 must not clear it
    c.save("zcodejwttoken", "JWT2").unwrap();
    assert!(!o.logout_if_current_credential_request("https://x.example/a", Some("Bearer JWT")).unwrap());
    assert_eq!(o.get_active_provider().unwrap().as_deref(), Some("zai"));
}

#[test]
fn unauthorized_logout_swallows_cleanup_failure_but_manual_logout_throws() {
    let d = tempfile::tempdir().unwrap();
    let (c, o) = setup(&d);
    o.set_provider_logout(Arc::new(|_, _| Err(reev_services::ServiceError::Invalid("cleanup failed".into()))));
    signed_in(&c, "zai");
    assert!(o.logout_if_current_credential_request("https://x.example/a", Some("Bearer JWT")).unwrap());
    assert!(o.get_active_provider().unwrap().is_none());
    signed_in(&c, "zai");
    assert!(o.logout(None).is_err());
    assert!(o.get_active_provider().unwrap().is_none(), "credentials are cleared even when cleanup fails");
}

#[test]
fn unlink_of_non_current_provider_is_a_noop() {
    let d = tempfile::tempdir().unwrap();
    let (c, o) = setup(&d);
    let events = Arc::new(Mutex::new(0usize));
    let ev = events.clone();
    o.on_did_change_session(Arc::new(move |_| *ev.lock().unwrap() += 1));
    signed_in(&c, "zai");
    c.save("oauth:bigmodel:access_token", "OLD").unwrap();
    o.logout(Some("bigmodel")).unwrap();
    assert_eq!(o.get_active_provider().unwrap().as_deref(), Some("zai"));
    assert_eq!(c.load("oauth:bigmodel:access_token").unwrap().as_deref(), Some("OLD"));
    assert_eq!(*events.lock().unwrap(), 0);
    o.logout(Some("zai")).unwrap();
    assert_eq!(*events.lock().unwrap(), 1);
}

#[test]
fn session_events_per_persist_and_logout_all() {
    let d = tempfile::tempdir().unwrap();
    let (_c, o) = setup(&d);
    let events = Arc::new(Mutex::new(Vec::<String>::new()));
    let ev = events.clone();
    o.on_did_change_session(Arc::new(move |s| ev.lock().unwrap().push(s.to_string())));
    login(&o, "zai");
    login(&o, "zai"); // same-account re-login still notifies
    assert_eq!(*events.lock().unwrap(), vec!["signed-in", "signed-in"]);
    // cancelled flow: no event
    let st = o.start_oauth("zai").unwrap();
    o.cancel_pending();
    let state = st["state"].as_str().unwrap();
    assert!(o.handle_callback(&format!("x://?state={state}&code=c")).is_err());
    assert_eq!(events.lock().unwrap().len(), 2);
    o.logout_all().unwrap();
    assert_eq!(events.lock().unwrap().last().unwrap(), "signed-out");
    assert_eq!(events.lock().unwrap().len(), 3);
}

#[test]
fn provider_logout_handler_deletes_account_key_and_refreshes() {
    let d = tempfile::tempdir().unwrap();
    let (c, _o) = setup(&d);
    let reasons = Arc::new(Mutex::new(Vec::<String>::new()));
    let r = reasons.clone();
    let h = create_oauth_provider_logout_handler(c.clone(), Some(Arc::new(move |why| { r.lock().unwrap().push(why.to_string()); Ok(()) })));
    let key = "account-provider:coding-plan:account%3Azai-individual-coding-plan:account:acct-1:api-key";
    c.save(key, "sk").unwrap();
    h("zai", Some("acct-1")).unwrap();
    assert!(c.load(key).unwrap().is_none());
    h("bigmodel", Some("  ")).unwrap();
    h("other", Some("x")).unwrap();
    assert_eq!(*reasons.lock().unwrap(), vec!["oauth-logout:zai", "oauth-logout:bigmodel"]);
}
