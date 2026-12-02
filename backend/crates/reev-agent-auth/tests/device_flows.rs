mod common;
use common::*;
use reev_agent_auth::codex_legacy::CodexLegacy;
use reev_agent_auth::device::DeviceFlow;
use reev_agent_auth::http::Http;
use reev_agent_auth::util::*;
use reev_agent_auth::AuthError;
use serde_json::json;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

#[test]
fn generic_device_flow_with_pkce_pending_slowdown_refresh() {
    let polls = Arc::new(AtomicU32::new(0));
    let p2 = polls.clone();
    let f = serve(move |r| match r.path.as_str() {
        "/device" => {
            let f = r.form();
            assert!(f.contains_key("code_challenge") && f["code_challenge_method"] == "S256");
            json_resp(200, json!({"device_code":"dc","user_code":"ABCD-1234","verification_uri":"https://x/verify","verification_uri_complete":"https://x/verify?c=ABCD","interval":1,"expires_in":600}))
        }
        "/token" => {
            let f = r.form();
            if f["grant_type"] == "refresh_token" {
                return if f["refresh_token"] == "rt-a" { json_resp(200, json!({"access_token":"at-b","refresh_token":"rt-b","expires_in":3600})) } else { json_resp(400, json!({"error":"invalid_grant"})) };
            }
            assert_eq!(f["device_code"], "dc");
            assert!(!f["code_verifier"].is_empty());
            match p2.fetch_add(1, Ordering::SeqCst) {
                0 => json_resp(200, json!({"error":"authorization_pending"})), // github style: 200 + error
                1 => json_resp(400, json!({"error":"slow_down"})),
                _ => json_resp(200, json!({"access_token":"at-a","refresh_token":"rt-a","expires_in":3600,"resource_url":"portal.example.ai"})),
            }
        }
        _ => json_resp(404, json!({})),
    });
    let mut flow = DeviceFlow::qwen();
    flow.device_url = format!("{}/device", f.base);
    flow.token_url = format!("{}/token", f.base);
    let http = Http::default();
    let dc = flow.start(&http).unwrap();
    assert_eq!(dc.user_code, "ABCD-1234");
    let sleeps = std::cell::RefCell::new(vec![]);
    let t = flow.wait(&http, &dc, &|d| sleeps.borrow_mut().push(d.as_secs())).unwrap();
    assert_eq!(sleeps.into_inner(), vec![1, 1, 6], "slow_down adds 5s");
    assert_eq!(t.extra["resource_url"], "portal.example.ai");
    let t2 = flow.refresh(&http, &t).unwrap();
    assert_eq!(t2.access_token, "at-b");
    assert_eq!(t2.extra["resource_url"], "portal.example.ai");
    let mut dead = t2.clone();
    dead.refresh_token = Some("zzz".into());
    assert!(matches!(flow.refresh(&http, &dead), Err(AuthError::SignInExpired(_))));
    let _ = (flow.client_id.len(), unix_now());
}

#[test]
fn device_denied() {
    let f = serve(|r| match r.path.as_str() {
        "/device" => json_resp(200, json!({"device_code":"dc","user_code":"U","verification_uri":"https://x","interval":1})),
        _ => json_resp(400, json!({"error":"access_denied"})),
    });
    let mut flow = DeviceFlow::github_copilot();
    flow.device_url = format!("{}/device", f.base);
    flow.token_url = format!("{}/t", f.base);
    let http = Http::default();
    let dc = flow.start(&http).unwrap();
    assert!(matches!(flow.wait(&http, &dc, &|_| {}), Err(AuthError::Denied(_))));
}

#[test]
fn codex_legacy_device_flow_and_account_header() {
    let n = Arc::new(AtomicU32::new(0));
    let n2 = n.clone();
    let f = serve(move |r| match r.path.as_str() {
        "/api/accounts/deviceauth/usercode" => {
            assert_eq!(r.json()["client_id"], "app_EMoamEEZ73f0CkXaXp7hrann");
            json_resp(200, json!({"device_auth_id":"da1","user_code":"WXYZ-9999","interval":"1"}))
        }
        "/api/accounts/deviceauth/token" => {
            if n2.fetch_add(1, Ordering::SeqCst) == 0 { json_resp(403, json!({})) } else { json_resp(200, json!({"authorization_code":"ac","code_verifier":"cv"})) }
        }
        "/oauth/token" => {
            let f = r.form();
            let claims = b64url(json!({"https://api.openai.com/auth":{"chatgpt_account_id":"acct-42"}}).to_string().as_bytes());
            let idt = format!("e30.{claims}.sig");
            if f["grant_type"] == "authorization_code" {
                assert!(f["redirect_uri"].ends_with("/deviceauth/callback") && f["code_verifier"] == "cv");
            }
            json_resp(200, json!({"access_token":"A","refresh_token":"R","id_token":idt,"expires_in":3600}))
        }
        _ => json_resp(404, json!({})),
    });
    let c = CodexLegacy { issuer: f.base.clone(), backend_base: "https://chatgpt.com/backend-api/codex".into(), ..Default::default() };
    let http = Http::default();
    let dc = c.start(&http).unwrap();
    assert_eq!(dc.user_code, "WXYZ-9999");
    let t = c.wait(&http, &dc, &|_| {}, 5).unwrap();
    assert_eq!(t.account.account_id.as_deref(), Some("acct-42"));
    let h = c.headers(&t, "reev");
    assert!(h.contains(&("chatgpt-account-id".to_string(), "acct-42".to_string())));
    let t2 = c.refresh(&http, &t).unwrap();
    assert_eq!(t2.account.account_id.as_deref(), Some("acct-42"));
}

#[test]
fn codex_browser_flow_matches_9router_authorize_shape() {
    use reev_agent_auth::codex_legacy::CODEX_REDIRECT;
    let c = CodexLegacy::default();
    let p = c.begin_browser(CODEX_REDIRECT).unwrap();
    let u = &p.authorize_url;
    assert!(u.starts_with("https://auth.openai.com/oauth/authorize?"), "{u}");
    for needle in [
        "response_type=code",
        "client_id=app_EMoamEEZ73f0CkXaXp7hrann",
        "redirect_uri=http%3A%2F%2Flocalhost%3A1455%2Fauth%2Fcallback",
        "scope=openid%20profile%20email%20offline_access",
        "code_challenge_method=S256",
        "id_token_add_organizations=true",
        "codex_cli_simplified_flow=true",
        "originator=codex_cli_rs",
        "state=",
    ] {
        assert!(u.contains(needle), "missing {needle} in {u}");
    }
    // none of the siwc dynamic-client params
    assert!(!u.contains("ext_agent_host_id") && !u.contains("resource=") && !u.contains("agent_name_hint") && !u.contains("dynamic_agent_client"), "{u}");
    assert!(!u.contains("code_verifier"), "{u}");
    // loopback aliases accepted, anything else rejected
    assert!(c.begin_browser("http://127.0.0.1:1455/auth/callback").is_ok());
    assert!(c.begin_browser("https://evil.example/cb").is_err());
    assert!(c.begin_browser("http://localhost:1455/other").is_err());
    // denied and state-mismatch are rejected before any token exchange (no network needed)
    let http = Http::default();
    assert!(matches!(c.complete_browser(&http, &p, "error=access_denied&state=x"), Err(AuthError::Denied(_))));
    assert!(matches!(c.complete_browser(&http, &p, "code=x&state=wrong"), Err(AuthError::State(_))));
}

#[test]
fn codex_browser_exchange_extracts_account_claims_and_refresh_keeps_scope() {
    use reev_agent_auth::codex_legacy::CODEX_REDIRECT;
    let f = serve(move |r| match r.path.as_str() {
        "/oauth/token" => {
            let fm = r.form();
            assert_eq!(fm["client_id"], "app_EMoamEEZ73f0CkXaXp7hrann");
            if fm["grant_type"] == "refresh_token" {
                assert_eq!(fm["refresh_token"], "R");
                assert_eq!(fm["scope"], "openid profile email offline_access", "9router sends the identity scopes on refresh");
                return json_resp(200, json!({"access_token":"A2","refresh_token":"R2","expires_in":3600}));
            }
            assert_eq!(fm["grant_type"], "authorization_code");
            assert_eq!(fm["redirect_uri"], CODEX_REDIRECT);
            assert!(!fm["code_verifier"].is_empty());
            let claims = b64url(json!({"sub":"u-1","email":"a@b.c","https://api.openai.com/auth":{"chatgpt_account_id":"acct-9","chatgpt_plan_type":"plus"}}).to_string().as_bytes());
            json_resp(200, json!({"access_token":"A","refresh_token":"R","id_token":format!("e30.{claims}.sig"),"expires_in":3600,"scope":"openid profile email offline_access"}))
        }
        _ => json_resp(404, json!({})),
    });
    let c = CodexLegacy { issuer: f.base.clone(), ..Default::default() };
    let http = Http::default();
    let p = c.begin_browser(CODEX_REDIRECT).unwrap();
    let t = c.complete_browser(&http, &p, &format!("code=abc&state={}", p.state)).unwrap();
    assert_eq!(t.account.email.as_deref(), Some("a@b.c"));
    assert_eq!(t.account.subject.as_deref(), Some("u-1"));
    assert_eq!(t.account.account_id.as_deref(), Some("acct-9"));
    assert_eq!(t.extra.get("chatgpt_plan_type").map(|s| s.as_str()), Some("plus"));
    assert_eq!(t.scopes, ["openid", "profile", "email", "offline_access"]);
    let t2 = c.refresh(&http, &t).unwrap();
    assert_eq!(t2.access_token, "A2");
    assert_eq!(t2.account.email.as_deref(), Some("a@b.c"), "claims carry over when refresh omits id_token");
    assert_eq!(t2.account.account_id.as_deref(), Some("acct-9"));
    assert_eq!(t2.extra.get("chatgpt_plan_type").map(|s| s.as_str()), Some("plus"));
}
