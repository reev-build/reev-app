#![allow(clippy::type_complexity)]
use reev_services::oauth::{OAuthProviderAdapter, TokenSet};
use reev_services::oauth_providers::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

struct Mock { calls: Mutex<Vec<(String, String, Option<String>, Vec<(String, String)>)>>, routes: Vec<(&'static str, u16, Value)> }
impl HttpClient for Mock {
    fn send(&self, r: HttpRequest) -> Result<HttpResponse, String> {
        self.calls.lock().unwrap().push((r.method.into(), r.url.clone(), r.body.clone(), r.headers.clone()));
        for (frag, st, body) in &self.routes { if r.url.contains(frag) { return Ok(HttpResponse { status: *st, body: body.to_string() }); } }
        Err("no route".into())
    }
}
fn mock(routes: Vec<(&'static str, u16, Value)>) -> Arc<Mock> { Arc::new(Mock { calls: Mutex::new(vec![]), routes }) }
fn env() -> HashMap<String, String> { HashMap::new() }

#[test]
fn configs_defaults_and_env() {
    let z = zai_config(&env()).unwrap();
    assert_eq!(z.authorize_url, "https://chat.z.ai/api/oauth/authorize");
    assert_eq!(z.token_url, "https://zcode.z.ai/api/v1/oauth/token");
    assert_eq!(z.business_login_url.as_deref(), Some("https://api.z.ai/api/auth/z/login"));
    assert_eq!(z.app_id, "client_P8X5CMWmlaRO9gyO-KSqtg");
    assert_eq!(z.redirect_uri, "https://zcode.z.ai/app/oauth/login?redirect=zcode%3A%2F%2Foauth%2Fcallback&app_version=3.4.0");
    let b = bigmodel_config(&env()).unwrap();
    assert_eq!(b.authorize_url, "https://bigmodel.cn/login");
    assert_eq!(b.userinfo_url, "https://bigmodel.cn/api/biz/customer/getCustomerInfo");
    assert_eq!(b.app_id, "zcode");
    let mut e = env();
    e.insert("ZCODE_BASE_URL".into(), "http://localhost:9000/x".into());
    e.insert("ZAI_OAUTH_CLIENT_ID".into(), " abc ".into());
    e.insert("BIGMODEL_OAUTH_ENABLED".into(), "false".into());
    assert_eq!(zai_config(&e).unwrap().token_url, "http://localhost:9000/api/v1/oauth/token");
    assert_eq!(zai_config(&e).unwrap().app_id, "abc");
    assert!(!bigmodel_config(&e).unwrap().enabled);
    e.insert("ZCODE_BASE_URL".into(), "ftp://x".into());
    assert!(zai_config(&e).is_err());
}

#[test]
fn authorize_urls() {
    let h = mock(vec![]);
    let z = ZaiAdapter::new(zai_config(&env()).unwrap(), h.clone());
    let u = z.authorize_url("st1");
    assert!(u.starts_with("https://chat.z.ai/api/oauth/authorize?redirect_uri=https%3A%2F%2Fzcode.z.ai%2Fapp%2Foauth%2Flogin%3F"));
    assert!(u.contains("&response_type=code&client_id=client_P8X5CMWmlaRO9gyO-KSqtg&state=st1"));
    let b = BigModelAdapter::new(bigmodel_config(&env()).unwrap(), h);
    assert!(b.authorize_url("s").starts_with("https://bigmodel.cn/login?redirect="));
    assert!(b.authorize_url("s").ends_with("&appId=zcode&state=s"));
}

#[test]
fn callback_parsing() {
    let h = mock(vec![]);
    let z = ZaiAdapter::new(zai_config(&env()).unwrap(), h.clone());
    let b = BigModelAdapter::new(bigmodel_config(&env()).unwrap(), h);
    assert_eq!(z.parse_callback_params("zcode://oauth/callback?code=a%2Fb&state=s").unwrap(), ("a/b".into(), "s".into()));
    assert_eq!(z.parse_callback_params("zcode://oauth/callback?authCode=x&state=s").unwrap().0, "x");
    assert_eq!(b.parse_callback_params("zcode://oauth/callback?authCode=1&code=2&state=s").unwrap().0, "1");
    assert!(b.parse_callback_params("zcode://oauth/callback?code=1").is_err());
    assert_eq!(percent_decode("a%2"), "a%2");
    assert_eq!(percent_decode("%e4%bd%a0+x"), "你 x");
}

#[test]
fn zai_exchange_business_token_and_profile() {
    let h = mock(vec![
        ("/api/v1/oauth/token", 200, json!({"code": 0, "data": {"token": "jwt", "zai": {"access_token": "oauth-at"}, "user": {"user_id": "u1", "name": " Ann ", "email": "a@x"}}})),
        ("/api/auth/z/login", 200, json!({"code": 200, "data": {"access_token": "biz", "expires_in": 3600}})),
    ]);
    let z = ZaiAdapter::new(zai_config(&env()).unwrap(), h.clone());
    let (t, p) = z.exchange_code_with_state("CODE", "ST").unwrap();
    assert_eq!(t, TokenSet { access_token: "biz".into(), refresh_token: None, zcode_jwt_token: Some("jwt".into()) });
    assert_eq!(p["username"], "Ann");
    assert_eq!(p["id"], "u1");
    let calls = h.calls.lock().unwrap();
    let body: Value = serde_json::from_str(calls[0].2.as_ref().unwrap()).unwrap();
    assert_eq!(body, json!({"provider": "zai", "code": "CODE", "redirect_uri": zai_config(&env()).unwrap().redirect_uri, "state": "ST"}));
    assert_eq!(serde_json::from_str::<Value>(calls[1].2.as_ref().unwrap()).unwrap(), json!({"token": "oauth-at"}));
    drop(calls);
    // business token cache: a second resolve of the same token does not call login again
    z.normalize_polled(TokenSet { access_token: "oauth-at".into(), refresh_token: None, zcode_jwt_token: None }).unwrap();
    assert_eq!(h.calls.lock().unwrap().len(), 2);
}

#[test]
fn zai_failures_and_userinfo_fallback() {
    let bad = mock(vec![("/oauth/token", 200, json!({"code": 1, "msg": " nope "}))]);
    let z = ZaiAdapter::new(zai_config(&env()).unwrap(), bad);
    assert_eq!(z.exchange_code_with_state("c", "s").unwrap_err().to_string(), "nope");
    let nojwt = mock(vec![("/oauth/token", 200, json!({"code": 0, "data": {}}))]);
    assert!(ZaiAdapter::new(zai_config(&env()).unwrap(), nojwt).exchange_code_with_state("c", "s").unwrap_err().to_string().contains("data.token"));
    let http500 = mock(vec![("/oauth/token", 500, json!({"message": "boom"}))]);
    assert_eq!(ZaiAdapter::new(zai_config(&env()).unwrap(), http500).exchange_code_with_state("c", "s").unwrap_err().to_string(), "boom");
    // business login failure collapses to zai_oauth_required
    let nologin = mock(vec![("/oauth/token", 200, json!({"code": 0, "data": {"token": "j", "zai": {"access_token": "a"}}})), ("/z/login", 401, json!({}))]);
    assert_eq!(ZaiAdapter::new(zai_config(&env()).unwrap(), nologin).exchange_code_with_state("c", "s").unwrap_err().to_string(), "zai_oauth_required");
    // no backend user => userinfo with Bearer
    let h = mock(vec![
        ("/oauth/token", 200, json!({"code": 0, "data": {"token": "j", "zai": {"access_token": "a"}, "user": {}}})),
        ("/z/login", 200, json!({"code": 0, "data": {"accessToken": "biz"}})),
        ("/oauth/userinfo", 200, json!({"data": {"sub": "S", "preferred_username": "pu", "picture": "http://p"}})),
    ]);
    let (_, p) = ZaiAdapter::new(zai_config(&env()).unwrap(), h.clone()).exchange_code_with_state("c", "s").unwrap();
    assert_eq!((p["id"].as_str(), p["username"].as_str(), p["avatarUrl"].as_str()), (Some("S"), Some("pu"), Some("http://p")));
    let calls = h.calls.lock().unwrap();
    assert!(calls[2].3.iter().any(|(k, v)| k == "Authorization" && v == "Bearer biz"));
}

#[test]
fn avatar_normalization() {
    assert_eq!(normalize_avatar("https://x/a.png").unwrap(), "https://x/a.png");
    assert!(normalize_avatar("  ").is_none());
    // PNG magic base64
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAE=";
    assert_eq!(normalize_avatar(png).unwrap(), format!("data:image/png;base64,{png}"));
    assert_eq!(normalize_avatar("short").unwrap(), "short");
}

#[test]
fn bigmodel_exchange_and_userinfo() {
    let h = mock(vec![
        ("/api/v1/oauth/token", 200, json!({"code": 0, "data": {"token": "jwt", "bigmodel": {"access_token": " bm ", "refresh_token": "rt"}}})),
        ("getCustomerInfo", 200, json!({"data": {"customerNumber": "42", "customerName": " ", "nickName": "Nick", "avatar": "av"}})),
    ]);
    let b = BigModelAdapter::new(bigmodel_config(&env()).unwrap(), h.clone());
    let (t, p) = b.exchange_code_with_state("c", "s").unwrap();
    assert_eq!((t.access_token.as_str(), t.refresh_token.as_deref(), t.zcode_jwt_token.as_deref()), ("bm", Some("rt"), Some("jwt")));
    assert_eq!((p["id"].as_str(), p["username"].as_str(), p["avatarUrl"].as_str()), (Some("42"), Some("Nick"), Some("av")));
    // bare token, no Bearer
    assert!(h.calls.lock().unwrap()[1].3.iter().any(|(k, v)| k == "Authorization" && v == "bm"));
    // jwt-as-access shortcut: no network
    let p = b.fetch_user_info(&TokenSet { access_token: "j".into(), refresh_token: None, zcode_jwt_token: Some("j".into()) }).unwrap();
    assert_eq!(p["displayName"], "User");
    assert_eq!(h.calls.lock().unwrap().len(), 2);
    // missing business token
    let h = mock(vec![("/oauth/token", 200, json!({"code": 0, "data": {"token": "jwt"}}))]);
    assert!(BigModelAdapter::new(bigmodel_config(&env()).unwrap(), h).exchange_code_with_state("c", "s").unwrap_err().to_string().contains("bigmodel.access_token"));
    // business code failure
    let h = mock(vec![("/oauth/token", 200, json!({"code": 7, "msg": ""}))]);
    assert!(BigModelAdapter::new(bigmodel_config(&env()).unwrap(), h).exchange_code_with_state("c", "s").unwrap_err().to_string().contains("code: 7"));
    // legacy
    let h = mock(vec![]);
    let b = BigModelAdapter::new(bigmodel_config(&env()).unwrap(), h);
    let l = b.load_legacy(&|k| match k { "auth_token" => Some("a".into()), "refresh_token" => Some("r".into()), _ => None }).unwrap();
    assert_eq!((l.access_token.as_str(), l.refresh_token.as_deref()), ("a", Some("r")));
    assert!(b.load_legacy(&|_| None).is_none());
}

#[test]
fn default_adapters_order_and_service_flow() {
    let h = mock(vec![
        ("/api/v1/oauth/token", 200, json!({"code": 0, "data": {"token": "jwt", "bigmodel": {"access_token": "bm"}}})),
        ("getCustomerInfo", 200, json!({"data": {"customerNumber": "1", "customerName": "N"}})),
    ]);
    let ad = default_adapters(&env(), h).unwrap();
    assert_eq!(ad.iter().map(|a| a.id()).collect::<Vec<_>>(), vec!["bigmodel", "zai"]);
    let d = tempfile::tempdir().unwrap();
    let creds = Arc::new(reev_services::credential::CredentialService::new(d.path().join("c"), reev_services::cipher::Cipher::from_secret("k")));
    let svc = reev_services::oauth::OAuthService::new(creds, ad);
    let st = svc.start_oauth("bigmodel").unwrap()["state"].as_str().unwrap().to_string();
    let r = svc.handle_callback(&format!("zcode://oauth/callback?authCode=A%2B&state={st}")).unwrap().unwrap();
    assert_eq!(r["provider"], "bigmodel");
}

// ---- CLI polling flow ----
use reev_services::oauth::{OAuthService, PollingConfig};

fn now_s() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64 }

fn polling_svc(routes: Vec<(&'static str, u16, Value)>, provider_http: Arc<Mock>) -> (OAuthService, tempfile::TempDir, Arc<Mock>) {
    let d = tempfile::tempdir().unwrap();
    let creds = Arc::new(reev_services::credential::CredentialService::new(d.path().join("c"), reev_services::cipher::Cipher::from_secret("k")));
    let h = mock(routes);
    let svc = OAuthService::new(creds, default_adapters(&env(), provider_http).unwrap());
    svc.set_polling(PollingConfig { http: h.clone(), env: env() });
    (svc, d, h)
}
fn init_ok(provider: &str) -> Value {
    json!({"code": 0, "data": {"flow_id": "f 1", "authorize_url": format!("https://x.example/auth?state=ST1&redirect_uri=old&x=1&provider={provider}"), "expires_at": now_s() + 300, "poll_interval_sec": 2}})
}

#[test]
fn polling_bigmodel_full_flow() {
    let ready = json!({"code": 0, "data": {"status": "ready", "token": "jwt", "user": {"user_id": "u9", "email": "e@x"}, "bigmodel": {"access_token": "bm", "refresh_token": "rr"}}});
    let (svc, _d, h) = polling_svc(vec![("/cli/init", 200, init_ok("bigmodel")), ("/cli/poll/", 200, ready)], mock(vec![]));
    let r = svc.start_oauth_with_polling("bigmodel").unwrap();
    assert_eq!(r["state"], "ST1");
    let url = r["authorizeUrl"].as_str().unwrap();
    assert!(url.starts_with("https://x.example/auth?state=ST1&redirect_uri=old&x=1&provider=bigmodel&redirect=https%3A%2F%2Fzcode.z.ai%2Fapp%2Foauth%2Flogin"), "{url}");
    let calls = h.calls.lock().unwrap().clone();
    assert!(calls[0].3.iter().any(|(k, v)| k == "Authorization" && v.starts_with("Bearer ") && v.len() == 7 + 64));
    drop(calls);
    let out = svc.poll_pending_oauth().unwrap().unwrap();
    assert_eq!(out["provider"], "bigmodel");
    assert_eq!(out["user"]["username"], "e@x");
    assert_eq!(svc.get_active_provider().unwrap().as_deref(), Some("bigmodel"));
    let calls = h.calls.lock().unwrap();
    assert!(calls[1].1.ends_with("/api/v1/oauth/cli/poll/f%201"), "{}", calls[1].1);
    drop(calls);
    // flow consumed
    assert!(svc.poll_pending_oauth().unwrap().is_none());
}

#[test]
fn polling_pending_interval_and_errors() {
    // pending then too early
    let (svc, _d, h) = polling_svc(vec![("/cli/init", 200, init_ok("zai")), ("/cli/poll/", 200, json!({"code": 0, "data": {"status": "pending"}}))], mock(vec![]));
    svc.start_oauth_with_polling("zai").unwrap();
    assert!(svc.poll_pending_oauth().unwrap().is_none());
    assert!(svc.poll_pending_oauth().unwrap().is_none()); // within interval: no request
    assert_eq!(h.calls.lock().unwrap().len(), 2);
    // terminal 4xx ends the flow with an error
    let (svc, _d, _h) = polling_svc(vec![("/cli/init", 200, init_ok("zai")), ("/cli/poll/", 404, json!({"message": "gone"}))], mock(vec![]));
    svc.start_oauth_with_polling("zai").unwrap();
    assert_eq!(svc.poll_pending_oauth().unwrap_err().to_string(), "gone");
    assert!(svc.poll_pending_oauth().unwrap().is_none());
    // 5xx and 429 retry silently
    let (svc, _d, _h) = polling_svc(vec![("/cli/init", 200, init_ok("zai")), ("/cli/poll/", 503, json!({}))], mock(vec![]));
    svc.start_oauth_with_polling("zai").unwrap();
    assert!(svc.poll_pending_oauth().unwrap().is_none());
    // failed status
    let (svc, _d, _h) = polling_svc(vec![("/cli/init", 200, init_ok("zai")), ("/cli/poll/", 200, json!({"code": 0, "data": {"status": "failed"}}))], mock(vec![]));
    svc.start_oauth_with_polling("zai").unwrap();
    assert!(svc.poll_pending_oauth().unwrap_err().to_string().contains("failed"));
}

#[test]
fn polling_init_validation_and_zai_normalization() {
    let bad = |d: Value| { let (svc, _d, _h) = polling_svc(vec![("/cli/init", 200, d)], mock(vec![])); svc.start_oauth_with_polling("zai").unwrap_err().to_string() };
    let ok = init_ok("zai");
    let mut http_url = ok.clone(); http_url["data"]["authorize_url"] = json!("http://x.example/a?state=s");
    assert!(bad(http_url).contains("invalid"));
    let mut nostate = ok.clone(); nostate["data"]["authorize_url"] = json!("https://x.example/a");
    assert!(bad(nostate).contains("invalid"));
    let mut slow = ok.clone(); slow["data"]["poll_interval_sec"] = json!(9999);
    assert!(bad(slow).contains("invalid"));
    assert_eq!(bad(json!({"code": 5, "msg": " denied "})), "denied");
    // zai ready => business token through the provider http
    let ready = json!({"code": 0, "data": {"status": "ready", "token": "jwt", "user": {"user_id": "z1", "name": "Zed"}, "zai": {"access_token": "oauth"}}});
    let (svc, _d, _h) = polling_svc(vec![("/cli/init", 200, init_ok("zai")), ("/cli/poll/", 200, ready)], mock(vec![("/z/login", 200, json!({"code": 0, "data": {"access_token": "biz"}}))]));
    let r = svc.start_oauth_with_polling("zai").unwrap();
    assert!(r["authorizeUrl"].as_str().unwrap().contains("redirect_uri=https%3A%2F%2Fzcode.z.ai"));
    let out = svc.poll_pending_oauth().unwrap().unwrap();
    assert_eq!(out["user"]["id"], "z1");
}

#[test]
fn switching_provider_clears_the_other() {
    let h = mock(vec![("/oauth/token", 200, json!({"code": 0, "data": {"token": "j", "bigmodel": {"access_token": "bm"}}})), ("getCustomerInfo", 200, json!({"data": {"customerNumber": "1"}}))]);
    let (svc, _d, _) = polling_svc(vec![], h);
    let st = svc.start_oauth("bigmodel").unwrap()["state"].as_str().unwrap().to_string();
    svc.handle_callback(&format!("zcode://oauth/callback?code=c&state={st}")).unwrap().unwrap();
    assert_eq!(svc.get_active_provider().unwrap().as_deref(), Some("bigmodel"));
}

#[test]
fn ureq_client_against_local_server() {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let t = std::thread::spawn(move || {
        for status in ["200 OK", "404 Not Found"] {
            let (mut s, _) = l.accept().unwrap();
            let mut buf = [0u8; 2048];
            let n = s.read(&mut buf).unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).to_lowercase();
            assert!(req.contains("authorization: bearer t"));
            let body = if status.starts_with("200") { r#"{"ok":true}"# } else { r#"{"message":"nf"}"# };
            write!(s, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        }
    });
    let c = reev_services::http_ureq::UreqClient::new();
    let mk = || HttpRequest { method: "GET", url: format!("http://127.0.0.1:{port}/x"), headers: vec![("Authorization".into(), "Bearer t".into())], body: None, timeout_ms: 5000 };
    let r = c.send(mk()).unwrap();
    assert_eq!((r.status, r.body.as_str()), (200, r#"{"ok":true}"#));
    let r = c.send(mk()).unwrap();
    assert_eq!(r.status, 404);
    t.join().unwrap();
    assert!(c.send(HttpRequest { method: "GET", url: "http://127.0.0.1:1/".into(), headers: vec![], body: None, timeout_ms: 500 }).is_err());
}
