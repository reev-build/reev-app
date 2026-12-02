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
