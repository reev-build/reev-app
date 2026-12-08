//! TS-to-Rust conformance ports: oauthService.test.ts attribution/state cases and
//! oauthCompletionRace.test.ts race semantics, against the sync port.
use reev_services::credential::CredentialService;
use reev_services::oauth::{OAuthProviderAdapter, OAuthService, TokenSet};
use reev_services::cipher::Cipher;
use reev_services::ServiceResult;
use serde_json::{json, Value};

struct Mock;
impl OAuthProviderAdapter for Mock {
    fn id(&self) -> &str { "zai" }
    fn label(&self) -> &str { "Z.AI" }
    fn authorize_url(&self, state: &str) -> String { format!("https://auth.example/authorize?state={state}") }
    fn exchange_code(&self, _code: &str) -> ServiceResult<(TokenSet, Value)> {
        Ok((
            TokenSet { access_token: "AT".into(), refresh_token: None, zcode_jwt_token: None },
            json!({"id":"u1","username":"ahmed","displayName":"Ahmed"}),
        ))
    }
    fn refresh(&self, _rt: &str) -> ServiceResult<TokenSet> {
        Ok(TokenSet { access_token: "AT2".into(), refresh_token: None, zcode_jwt_token: None })
    }
}

fn svc(d: &tempfile::TempDir) -> OAuthService {
    OAuthService::new(
        std::sync::Arc::new(CredentialService::new(d.path().join("c.json"), Cipher::from_secret("k"))),
        vec![Box::new(Mock)],
    )
}

fn attribution(svc: &OAuthService) -> Option<Value> {
    svc.load_attribution()
}

// "accepts attribution once and preserves the same state for the final authorization callback"
#[test]
fn attribution_once_then_code_same_state() {
    let d = tempfile::tempdir().unwrap();
    let o = svc(&d);
    let st = o.start_oauth("zai").unwrap();
    let state = st["state"].as_str().unwrap();
    let r = o.handle_callback(&format!("x://?state={state}&channel_id=launch&utm_source=web")).unwrap().unwrap();
    assert_eq!(r["kind"], "attribution");
    assert_eq!(r["provider"], "zai");
    assert_eq!(r["attribution"]["channel_id"], "launch");
    assert_eq!(attribution(&o).unwrap()["utm_source"], "web");
    // a second attribution-only callback for the same state is rejected
    let err = o.handle_callback(&format!("x://?state={state}&channel_id=again")).unwrap_err();
    assert_eq!(err.to_string(), "OAuth 归因回调已处理");
    // the state is still alive for the final code callback
    let r = o.handle_callback(&format!("x://?state={state}&code=c0de")).unwrap().unwrap();
    assert_eq!(r["provider"], "zai");
    assert_eq!(o.get_active_provider().unwrap().as_deref(), Some("zai"));
    // attribution from before the code survives
    assert_eq!(attribution(&o).unwrap()["channel_id"], "launch");
}

// "invalidates an attributed state when a new OAuth flow starts"
#[test]
fn new_flow_invalidates_attributed_state() {
    let d = tempfile::tempdir().unwrap();
    let o = svc(&d);
    let st = o.start_oauth("zai").unwrap();
    let state = st["state"].as_str().unwrap().to_string();
    o.handle_callback(&format!("x://?state={state}&channel_id=old")).unwrap();
    let st2 = o.start_oauth("zai").unwrap();
    let err = o.handle_callback(&format!("x://?state={state}&code=c0de")).unwrap_err();
    assert_eq!(err.to_string(), "OAuth state 不匹配或已过期");
    assert!(o.get_active_provider().unwrap().is_none());
    let r = o
        .handle_callback(&format!("x://?state={}&code=c0de", st2["state"].as_str().unwrap()))
        .unwrap()
        .unwrap();
    assert_eq!(r["provider"], "zai");
}

// "expires an attributed state after the OAuth timeout"
#[test]
fn attributed_state_expires() {
    let d = tempfile::tempdir().unwrap();
    let o = svc(&d).with_timeout(std::time::Duration::from_millis(1));
    let st = o.start_oauth("zai").unwrap();
    let state = st["state"].as_str().unwrap();
    o.handle_callback(&format!("x://?state={state}&channel_id=launch")).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(10));
    assert!(matches!(
        o.handle_callback(&format!("x://?state={state}&code=c0de")),
        Err(reev_services::ServiceError::Ui { code: "reev.error.OAUTH_FLOW_EXPIRED", .. })
    ));
}

// "preserves attribution from a late callback without parsing its code" (completionRace)
#[test]
fn late_duplicate_callback_preserves_attribution() {
    let d = tempfile::tempdir().unwrap();
    let o = svc(&d);
    let st = o.start_oauth("zai").unwrap();
    let state = st["state"].as_str().unwrap();
    o.handle_callback(&format!("x://?state={state}&code=c0de")).unwrap();
    // a late duplicate carrying attribution (and even a bogus code) dedups and saves attribution
    let r = o
        .handle_callback(&format!("x://?state={state}&code=late&channel_id=late-chan"))
        .unwrap()
        .unwrap();
    assert_eq!(r["kind"], "duplicate");
    assert_eq!(r["provider"], "zai");
    assert_eq!(attribution(&o).unwrap()["channel_id"], "late-chan");
}

// "cancellation skips a queued callback including its attribution" (completionRace)
#[test]
fn cancellation_skips_callback_and_attribution() {
    let d = tempfile::tempdir().unwrap();
    let o = svc(&d);
    let st = o.start_oauth("zai").unwrap();
    let state = st["state"].as_str().unwrap();
    o.cancel_pending();
    assert!(matches!(
        o.handle_callback(&format!("x://?state={state}&code=c0de&channel_id=x")),
        Err(reev_services::ServiceError::Ui { code: "reev.error.OAUTH_STATE_MISMATCH", .. })
    ));
    assert!(attribution(&o).is_none());
    assert!(o.get_active_provider().unwrap().is_none());
}

// "does not accept attribution after a completed flow is cancelled" (completionRace)
#[test]
fn no_attribution_after_completed_flow_logged_out() {
    let d = tempfile::tempdir().unwrap();
    let o = svc(&d);
    let st = o.start_oauth("zai").unwrap();
    let state = st["state"].as_str().unwrap();
    o.handle_callback(&format!("x://?state={state}&code=c0de")).unwrap();
    o.cancel_pending(); // TS cancelPending bumps the flow generation, invalidating the dedup window
    // a late attribution callback is rejected, not deduped
    assert!(matches!(
        o.handle_callback(&format!("x://?state={state}&channel_id=x")),
        Err(reev_services::ServiceError::Ui { code: "reev.error.OAUTH_STATE_MISMATCH", .. })
    ));
    assert!(attribution(&o).is_none());
}

// attribution riding the final code callback is persisted (runPendingSessionCompletion preserveAttribution)
#[test]
fn attribution_on_code_callback_persisted() {
    let d = tempfile::tempdir().unwrap();
    let o = svc(&d);
    let st = o.start_oauth("zai").unwrap();
    let state = st["state"].as_str().unwrap();
    let r = o
        .handle_callback(&format!("x://?state={state}&code=c0de&utm_campaign=spring"))
        .unwrap()
        .unwrap();
    assert_eq!(r["provider"], "zai");
    assert_eq!(attribution(&o).unwrap()["utm_campaign"], "spring");
}

// BigModel compatibility: authCode is accepted like code ("兼容 BigModel callback code 字段")
#[test]
fn auth_code_alias_accepted_once() {
    let d = tempfile::tempdir().unwrap();
    let o = svc(&d);
    let st = o.start_oauth("zai").unwrap();
    let state = st["state"].as_str().unwrap();
    let r = o.handle_callback(&format!("x://?state={state}&authCode=c0de")).unwrap().unwrap();
    assert_eq!(r["provider"], "zai");
    let dup = o.handle_callback(&format!("x://?state={state}&authCode=c0de")).unwrap().unwrap();
    assert_eq!(dup["kind"], "duplicate");
}

// trimmed/empty attribution values are dropped (parseOAuthLoginAttribution)
#[test]
fn attribution_values_trimmed_empty_dropped() {
    let d = tempfile::tempdir().unwrap();
    let o = svc(&d);
    let st = o.start_oauth("zai").unwrap();
    let state = st["state"].as_str().unwrap();
    let r = o
        .handle_callback(&format!("x://?state={state}&channel_id=%20%20&utm_source=%20web%20"))
        .unwrap()
        .unwrap();
    assert_eq!(r["kind"], "attribution");
    assert_eq!(r["attribution"], json!({"utm_source": "web"}));
}

// save_login_attribution round-trips through the credential repo (temporary expiring record
// written by an earlier branch revision is read back, per packages/services/test/oauthService.test.ts:922).
#[test]
fn attribution_roundtrip_and_corrupt_tolerance() {
    let d = tempfile::tempdir().unwrap();
    let o = svc(&d);
    o.save_login_attribution(&json!({"channel_id": "  web  ", "utm_source": "s", "other": "dropped"}))
        .unwrap();
    assert_eq!(attribution(&o).unwrap(), json!({"channel_id": "web", "utm_source": "s"}));
    // a corrupt stored record reads as absent instead of failing the session restore
    let creds = CredentialService::new(d.path().join("c.json"), Cipher::from_secret("k"));
    creds.save("oauth:login_attribution", "not json").unwrap();
    assert!(attribution(&o).is_none());
}

// "reads the temporary expiring attribution record written by an earlier branch revision"
#[test]
fn legacy_params_expiry_record_read() {
    let d = tempfile::tempdir().unwrap();
    let o = svc(&d);
    let creds = CredentialService::new(d.path().join("c.json"), Cipher::from_secret("k"));
    creds
        .save("oauth:login_attribution", r#"{"params":{"channel_id":"migrated-channel","utm_campaign":"launch"},"expiresAt":1}"#)
        .unwrap();
    assert_eq!(
        attribution(&o).unwrap(),
        json!({"channel_id": "migrated-channel", "utm_campaign": "launch"})
    );
}

// an attribution record reduced to nothing is deleted (repo.loadLoginAttribution)
#[test]
fn empty_attribution_record_deleted() {
    let d = tempfile::tempdir().unwrap();
    let o = svc(&d);
    let creds = CredentialService::new(d.path().join("c.json"), Cipher::from_secret("k"));
    creds.save("oauth:login_attribution", r#"{"other":"x"}"#).unwrap();
    assert!(attribution(&o).is_none());
    assert!(creds.load("oauth:login_attribution").unwrap().is_none());
}
