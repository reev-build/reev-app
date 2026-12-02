use reev_services::device_auth::*;
use reev_services::ServiceError;
use serde_json::Value;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

fn store() -> (tempfile::TempDir, DeviceAuthStore, Arc<AtomicI64>) {
    let d = tempfile::tempdir().unwrap();
    let t = Arc::new(AtomicI64::new(1_000_000));
    let t2 = t.clone();
    (d_keep(&d), DeviceAuthStore::with_clock(d.path().join("devices.json"), Box::new(move || t2.load(Ordering::SeqCst))), t)
}
fn d_keep(d: &tempfile::TempDir) -> tempfile::TempDir { let _ = d; tempfile::tempdir().unwrap() }
fn code(r: Result<Value, ServiceError>) -> String { match r.unwrap_err() { ServiceError::Project(m) => m, e => e.to_string() } }
fn s(v: &Value, k: &str) -> String { v[k].as_str().unwrap().to_string() }

fn pair(st: &DeviceAuthStore, who: &Requester, name: &str) -> Value {
    let c = st.create_code(who, "full").unwrap();
    st.redeem(&s(&c, "code"), name).unwrap()
}

#[test]
fn pair_authenticate_and_token_is_stored_hashed() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("devices.json");
    let st = DeviceAuthStore::open(path.clone());
    st.set_pin(Some("ab".repeat(32)));
    let c = st.create_code(&Requester::Local, "full").unwrap();
    assert_eq!(c["pin"], format!("sha256:{}", "ab".repeat(32)));
    let r = st.redeem(&s(&c, "code").to_lowercase(), "Pixel").unwrap();
    let token = s(&r, "token");
    assert_eq!(token.len(), 64);
    assert!(!std::fs::read_to_string(&path).unwrap().contains(&token));
    let dev = st.authenticate(&token, "peer").unwrap();
    assert_eq!(dev.name, "Pixel");
    assert_eq!(st.authenticate("0".repeat(64).as_str(), "peer").unwrap_err().to_string().contains("invalidToken"), true);
}

#[test]
fn replayed_and_expired_codes_fail() {
    let (_k, st, t) = store();
    let c = st.create_code(&Requester::Local, "full").unwrap();
    let code1 = s(&c, "code");
    st.redeem(&code1, "a").unwrap();
    assert_eq!(code(st.redeem(&code1, "b")), "pairing.invalidCode");
    // second device must be approved by a paired device, not the local owner
    assert_eq!(code(st.create_code(&Requester::Local, "full")), "pairing.notApproved");
    let first = st.list().unwrap()[0]["id"].as_str().unwrap().to_string();
    let c2 = st.create_code(&Requester::Device(first), "viewer").unwrap();
    t.fetch_add(CODE_TTL_MS + 1, Ordering::SeqCst);
    assert_eq!(code(st.redeem(&s(&c2, "code"), "late")), "pairing.invalidCode");
}

#[test]
fn bad_codes_lock_pairing() {
    let (_k, st, _t) = store();
    let c = st.create_code(&Requester::Local, "full").unwrap();
    for _ in 0..MAX_BAD_CODES { assert_eq!(code(st.redeem("WRONGCODE1", "x")), "pairing.invalidCode"); }
    assert_eq!(code(st.redeem(&s(&c, "code"), "x")), "pairing.locked");
    assert_eq!(code(st.create_code(&Requester::Local, "full")), "pairing.locked");
}

#[test]
fn revoked_rotated_and_viewer_rules() {
    let (_k, st, _t) = store();
    let a = pair(&st, &Requester::Local, "phone");
    let (aid, atok) = (s(&a, "deviceId"), s(&a, "token"));
    let c = st.create_code(&Requester::Device(aid.clone()), "viewer").unwrap();
    let v = st.redeem(&s(&c, "code"), "tablet").unwrap();
    let vid = s(&v, "deviceId");
    // a viewer cannot manage or approve
    assert_eq!(code(st.call(&Requester::Device(vid.clone()), "list", &[])), "auth.forbidden");
    assert_eq!(code(st.create_code(&Requester::Device(vid.clone()), "viewer")), "pairing.notApproved");
    // rotate: old token dies, new works
    let r = st.rotate(&aid).unwrap();
    assert!(st.authenticate(&atok, "p").is_err());
    assert!(st.authenticate(&s(&r, "token"), "p").is_ok());
    // revoke
    st.revoke(&vid).unwrap();
    assert!(st.authenticate(&s(&v, "token"), "p").is_err());
    assert_eq!(st.list().unwrap().as_array().unwrap().len(), 1);
    // revoke all
    assert_eq!(st.revoke_all().unwrap(), 1);
    assert!(st.authenticate(&s(&r, "token"), "p").is_err());
    // nothing paired any more: the local owner can bootstrap again
    assert!(st.create_code(&Requester::Local, "full").is_ok());
}

#[test]
fn auth_failures_are_rate_limited_per_peer() {
    let (_k, st, t) = store();
    let a = pair(&st, &Requester::Local, "phone");
    for _ in 0..MAX_AUTH_FAILURES { assert!(st.authenticate("bad", "evil").is_err()); }
    assert!(st.authenticate("bad", "evil").unwrap_err().to_string().contains("rateLimited"));
    // a valid token from the same peer is also refused while limited; other peers are unaffected
    assert!(st.authenticate(&s(&a, "token"), "evil").is_err());
    assert!(st.authenticate(&s(&a, "token"), "good").is_ok());
    t.fetch_add(AUTH_WINDOW_MS + 1, Ordering::SeqCst);
    assert!(st.authenticate(&s(&a, "token"), "evil").is_ok());
}
