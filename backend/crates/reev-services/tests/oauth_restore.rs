//! Ports of oauthService.test restoreCachedSession cases (local checks, JWT expiry, corrupt recovery).
use base64::Engine;
use reev_services::cipher::Cipher;
use reev_services::credential::CredentialService;
use reev_services::oauth::{jwt_expiration, JwtExpiration, OAuthProviderAdapter, OAuthService, TokenSet};
use reev_services::ServiceResult;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

struct Mock(&'static str, bool);
impl OAuthProviderAdapter for Mock {
    fn id(&self) -> &str { self.0 }
    fn label(&self) -> &str { self.0 }
    fn enabled(&self) -> bool { self.1 }
    fn authorize_url(&self, s: &str) -> String { format!("https://a.example/?state={s}") }
    fn exchange_code(&self, _c: &str) -> ServiceResult<(TokenSet, Value)> { unreachable!() }
    fn refresh(&self, _r: &str) -> ServiceResult<TokenSet> { unreachable!() }
}
fn setup(d: &tempfile::TempDir) -> (Arc<CredentialService>, OAuthService) {
    let c = Arc::new(CredentialService::new(d.path().join("c.json"), Cipher::from_secret("k")));
    (c.clone(), OAuthService::new(c, vec![Box::new(Mock("zai", true)), Box::new(Mock("bigmodel", true))]))
}
fn jwt(exp: i64) -> String {
    let e = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    format!("{}.{}.sig", e.encode(r#"{"alg":"none"}"#), e.encode(format!(r#"{{"exp":{exp}}}"#)))
}
const FAR: i64 = 4_000_000_000;
fn profile(c: &CredentialService, p: &str) { c.save(&format!("oauth:{p}:user_info"), r#"{"id":"u1","username":"a","displayName":"A","avatarUrl":"https://x/a.png"}"#).unwrap(); }

#[test]
fn jwt_expiration_cases() {
    let now = 1_000_000_000_000i64;
    assert_eq!(jwt_expiration(&jwt(1_000_000_000 + 20), now), JwtExpiration::Expired); // inside 30s skew
    assert_eq!(jwt_expiration(&jwt(1_000_000_000 + 60), now), JwtExpiration::Valid);
    assert_eq!(jwt_expiration(&jwt(1), now), JwtExpiration::Expired);
    assert_eq!(jwt_expiration(&jwt(0), now), JwtExpiration::Unknown);
    assert_eq!(jwt_expiration("not-a-jwt", now), JwtExpiration::Unknown);
    assert_eq!(jwt_expiration("a.!!!.c", now), JwtExpiration::Unknown);
    assert_eq!(jwt_expiration("opaque-token", now), JwtExpiration::Unknown);
}

#[test]
fn restore_returns_null_without_active_provider_or_profile() {
    let d = tempfile::tempdir().unwrap();
    let (c, o) = setup(&d);
    assert_eq!(o.restore_cached_session_state().unwrap()["status"], "signed-out");
    c.save("oauth:active_provider", "bigmodel").unwrap();
    assert_eq!(o.restore_cached_session_state().unwrap()["status"], "signed-out"); // cached user info missing
    assert!(o.restore_cached_session().unwrap().is_none());
}

#[test]
fn restores_from_cache_without_network_and_does_not_infer_legacy() {
    let d = tempfile::tempdir().unwrap();
    let (c, o) = setup(&d);
    c.save("oauth:active_provider", "bigmodel").unwrap();
    c.save("oauth:bigmodel:access_token", "tok").unwrap();
    profile(&c, "bigmodel");
    let r = o.restore_cached_session().unwrap().unwrap();
    assert_eq!(r, json!({"id":"u1","username":"a","displayName":"A","avatarUrl":"https://x/a.png"}));
}

#[test]
fn zai_requires_zcodejwttoken() {
    let d = tempfile::tempdir().unwrap();
    let (c, o) = setup(&d);
    c.save("oauth:active_provider", "zai").unwrap();
    c.save("oauth:zai:access_token", "tok").unwrap();
    profile(&c, "zai");
    assert_eq!(o.restore_cached_session_state().unwrap()["status"], "signed-out");
    c.save("zcodejwttoken", &jwt(FAR)).unwrap();
    assert_eq!(o.restore_cached_session_state().unwrap()["status"], "authenticated");
}

#[test]
fn unavailable_provider_is_cleared_to_signed_out() {
    let d = tempfile::tempdir().unwrap();
    let c = Arc::new(CredentialService::new(d.path().join("c.json"), Cipher::from_secret("k")));
    let o = OAuthService::new(c.clone(), vec![Box::new(Mock("zai", false))]);
    c.save("oauth:active_provider", "zai").unwrap();
    assert_eq!(o.restore_cached_session_state().unwrap()["status"], "signed-out");
    assert!(c.load("oauth:active_provider").unwrap().is_none());
}

#[test]
fn expired_jwt_invalidates_session_and_requires_reauthentication() {
    let d = tempfile::tempdir().unwrap();
    let (c, o) = setup(&d);
    let events = Arc::new(Mutex::new(Vec::<String>::new()));
    let ev = events.clone();
    o.on_did_change_session(Arc::new(move |s| ev.lock().unwrap().push(s.to_string())));
    let notified = Arc::new(Mutex::new(Vec::<(String, Option<String>)>::new()));
    let n = notified.clone();
    // cleanup failure must not turn the result back into a fake login
    o.set_provider_logout(Arc::new(move |p, id| { n.lock().unwrap().push((p.into(), id.map(String::from))); Err(reev_services::ServiceError::Invalid("x".into())) }));
    c.save("oauth:active_provider", "zai").unwrap();
    c.save("oauth:zai:access_token", &jwt(FAR)).unwrap();
    c.save("zcodejwttoken", &jwt(1)).unwrap();
    profile(&c, "zai");
    let r = o.restore_cached_session_state().unwrap();
    assert_eq!(r, json!({"status":"reauthentication-required","reason":"jwt-expired"}));
    assert!(c.load("oauth:active_provider").unwrap().is_none());
    assert!(c.load("zcodejwttoken").unwrap().is_none());
    assert!(c.load("oauth:zai:user_info").unwrap().is_none());
    assert_eq!(*events.lock().unwrap(), vec!["signed-out"]);
    assert_eq!(*notified.lock().unwrap(), vec![("zai".to_string(), Some("u1".to_string()))]);
    assert!(o.restore_cached_session().unwrap().is_none());
}

#[test]
fn expired_provider_access_token_also_invalidates() {
    let d = tempfile::tempdir().unwrap();
    let (c, o) = setup(&d);
    c.save("oauth:active_provider", "bigmodel").unwrap();
    c.save("oauth:bigmodel:access_token", &jwt(1)).unwrap();
    profile(&c, "bigmodel");
    assert_eq!(o.restore_cached_session_state().unwrap()["reason"], "jwt-expired");
}

#[test]
fn undecodable_token_stays_compatible() {
    let d = tempfile::tempdir().unwrap();
    let (c, o) = setup(&d);
    c.save("oauth:active_provider", "bigmodel").unwrap();
    c.save("oauth:bigmodel:access_token", "opaque").unwrap();
    profile(&c, "bigmodel");
    assert_eq!(o.restore_cached_session_state().unwrap()["status"], "authenticated");
}

#[test]
fn corrupt_active_provider_clears_session_and_notifies_even_when_cleanup_fails() {
    let d = tempfile::tempdir().unwrap();
    let (c, o) = setup(&d);
    let events = Arc::new(Mutex::new(Vec::<String>::new()));
    let ev = events.clone();
    o.on_did_change_session(Arc::new(move |s| ev.lock().unwrap().push(s.to_string())));
    let notified = Arc::new(Mutex::new(Vec::<String>::new()));
    let n = notified.clone();
    o.set_provider_logout(Arc::new(move |p, _| { n.lock().unwrap().push(p.into()); Err(reev_services::ServiceError::Invalid("write failed".into())) }));
    c.save("oauth:active_provider", "zai").unwrap();
    c.save("oauth:zai:access_token", "t").unwrap();
    // re-encrypt the file with a different key: every load now fails to decrypt
    let o2 = {
        let c2 = Arc::new(CredentialService::new(d.path().join("c.json"), Cipher::from_secret("other")));
        let o2 = OAuthService::new(c2, vec![Box::new(Mock("zai", true)), Box::new(Mock("bigmodel", true))]);
        let ev = events.clone();
        o2.on_did_change_session(Arc::new(move |s| ev.lock().unwrap().push(s.to_string())));
        let n = notified.clone();
        o2.set_provider_logout(Arc::new(move |p, _| { n.lock().unwrap().push(p.into()); Err(reev_services::ServiceError::Invalid("write failed".into())) }));
        o2
    };
    let _ = &o;
    assert!(o2.get_active_provider().unwrap().is_none());
    assert_eq!(*events.lock().unwrap(), vec!["signed-out"]);
    assert_eq!(*notified.lock().unwrap(), vec!["bigmodel", "zai"]);
}
