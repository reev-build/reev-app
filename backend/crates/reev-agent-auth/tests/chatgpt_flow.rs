mod common;
use common::*;
use reev_agent_auth::chatgpt::*;
use reev_agent_auth::loopback::LoopbackListener;
use reev_agent_auth::manager::AuthManager;
use reev_agent_auth::responses::*;
use reev_agent_auth::token::*;
use reev_agent_auth::util::*;
use reev_agent_auth::AuthError;
use ring::digest;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const CLIENT: &str = "oaiapp_testclient";

#[derive(Default)]
struct Idp {
    codes: HashMap<String, (String, String, String)>, // code -> (challenge, nonce, redirect)
    refresh: Option<String>,
    n: u32,
    grant_plan_scope: bool,
    break_nonce: bool,
    refresh_calls: u32,
    reject_refresh: bool,
}

/// Fake auth.openai.com + api.openai.com on one local server.
fn fake_openai(idp: Arc<Mutex<Idp>>) -> Fake {
    let base_cell: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
    let bc = base_cell.clone();
    let f = serve(move |r| {
        let base = bc.lock().unwrap().clone();
        let mut s = idp.lock().unwrap();
        match (r.method.as_str(), r.path.as_str()) {
            ("GET", "/.well-known/jwks.json") => json_resp(200, jwks()),
            ("GET", "/.well-known/openid-configuration") => json_resp(200, json!({"revocation_endpoint": format!("{base}/api/accounts/oauth/revoke")})),
            ("POST", "/api/accounts/oauth/revoke") => Resp { status: 200, ctype: "text/plain", body: String::new(), etag: None },
            ("POST", "/api/accounts/oauth/token") => {
                let f = r.form();
                if f.get("resource").map(String::as_str) != Some(&format!("{base}/v1")) {
                    return json_resp(400, json!({"error":"invalid_target"}));
                }
                if f["client_id"] != CLIENT {
                    return json_resp(400, json!({"error":"invalid_client"}));
                }
                s.n += 1;
                let n = s.n;
                let mut nonce = String::new();
                match f["grant_type"].as_str() {
                    "authorization_code" => {
                        let Some((ch, nn, redir)) = s.codes.remove(&f["code"]) else { return json_resp(400, json!({"error":"invalid_grant"})) };
                        let v = b64url(digest::digest(&digest::SHA256, f["code_verifier"].as_bytes()).as_ref());
                        if v != ch || f["redirect_uri"] != redir {
                            return json_resp(400, json!({"error":"invalid_grant"}));
                        }
                        nonce = if s.break_nonce { "wrong".into() } else { nn };
                    }
                    "refresh_token" => {
                        s.refresh_calls += 1;
                        if s.reject_refresh || s.refresh.as_deref() != Some(f["refresh_token"].as_str()) {
                            return json_resp(400, json!({"error":"invalid_grant"}));
                        }
                    }
                    _ => return json_resp(400, json!({"error":"unsupported_grant_type"})),
                }
                let rt = format!("rt{n}");
                s.refresh = Some(rt.clone());
                let scope = if s.grant_plan_scope { "chatgpt.tokens.use.direct email offline_access openid profile resource.invoke" } else { "email offline_access openid profile" };
                let mut out = json!({"access_token": format!("at{n}"), "refresh_token": rt, "token_type":"Bearer", "expires_in": 3600, "scope": scope});
                if f["grant_type"] == "authorization_code" {
                    out["id_token"] = json!(sign_jwt(json!({"iss": base, "aud": CLIENT, "sub":"user-1", "email":"me@example.com", "nonce": nonce, "exp": unix_now()+600})));
                }
                json_resp(200, out)
            }
            ("GET", "/v1/models") => {
                if r.headers.get("authorization").map(String::as_str) != Some("Bearer at1") && !r.headers["authorization"].starts_with("Bearer at") {
                    return json_resp(401, json!({}));
                }
                json_resp(200, json!({"models":[
                    {"slug":"m-sol","display_name":"Sol","visibility":"list","context_window":200000,"input_modalities":["text","image"],"supported_reasoning_levels":[{"effort":"low"},{"effort":"high"}]},
                    {"slug":"hidden","display_name":"Hidden","visibility":"hide"}]}))
            }
            ("POST", "/v1/responses") => {
                let b = r.json();
                assert_eq!(b["store"], false);
                assert_eq!(b["stream"], true);
                for k in UNSUPPORTED_FIELDS {
                    assert!(b.get(k).is_none(), "{k} must be stripped");
                }
                if r.headers["authorization"] == "Bearer limit" {
                    return json_resp(429, json!({"error":{"code":"subscription_sharing_usage_limit_exceeded"}}));
                }
                let ev = |v: Value| format!("data: {v}\n\n");
                let body = if r.headers["authorization"] == "Bearer midfail" {
                    ev(json!({"type":"response.output_text.delta","delta":"par"})) + &ev(json!({"type":"response.failed","response":{"error":{"code":"subscription_sharing_usage_limit_exceeded"}}}))
                } else if r.headers["authorization"] == "Bearer trunc" {
                    ev(json!({"type":"response.output_text.delta","delta":"par"}))
                } else {
                    assert!(b["instructions"].as_str().unwrap().contains("be brief"));
                    assert!(b["input"].as_array().unwrap().iter().all(|i| i["role"] != "system"));
                    ev(json!({"type":"response.output_text.delta","delta":"Hello"})) + &ev(json!({"type":"response.output_text.delta","delta":", world"})) + &ev(json!({"type":"response.completed","response":{}}))
                };
                Resp { status: 200, ctype: "text/event-stream", body, etag: None }
            }
            _ => json_resp(404, json!({})),
        }
    });
    *base_cell.lock().unwrap() = f.base.clone();
    f
}

fn cfg(base: &str) -> ChatGptConfig {
    let mut c = ChatGptConfig::new("REEV", "urn:uuid:11111111-2222-4333-8444-555555555555");
    c.issuer = base.to_string();
    c.api_base = format!("{base}/v1");
    c
}

/// Plays the browser: "authorizes" the URL at the fake IdP and hits the loopback redirect.
fn browser(idp: &Arc<Mutex<Idp>>, pending: &PendingAuth, tamper_state: bool, deny: bool) {
    let q: HashMap<String, String> = parse_query(&pending.authorize_url).into_iter().collect();
    assert_eq!(q["response_type"], "code");
    assert_eq!(q["code_challenge_method"], "S256");
    assert_eq!(q["redirect_uri"], pending.redirect_uri);
    assert!(q["redirect_uri"].starts_with("http://127.0.0.1:"));
    assert_eq!(q["ext_agent_host_id"], "urn:uuid:11111111-2222-4333-8444-555555555555");
    assert!(q["scope"].contains("chatgpt.tokens.use.direct") && q["scope"].contains("offline_access"));
    let code = "code-".to_string() + &random_token();
    idp.lock().unwrap().codes.insert(code.clone(), (q["code_challenge"].clone(), q["nonce"].clone(), q["redirect_uri"].clone()));
    let st = if tamper_state { "evil".to_string() } else { q["state"].clone() };
    let query = if deny { format!("error=access_denied&state={st}") } else { format!("code={code}&state={st}&client_id={CLIENT}") };
    let port: u16 = pending.redirect_uri.split(':').nth(2).unwrap().split('/').next().unwrap().parse().unwrap();
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(s, "GET /auth/callback?{query} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    let mut o = String::new();
    let _ = s.read_to_string(&mut o);
}

fn sign_in(idp: &Arc<Mutex<Idp>>, c: &ChatGpt, reg: Registration, tamper: bool, deny: bool) -> Result<TokenSet, AuthError> {
    let l = LoopbackListener::bind(0).unwrap();
    let pending = c.begin(&reg, &l.redirect_uri()).unwrap();
    let (i2, p2) = (idp.clone(), pending.clone());
    let h = std::thread::spawn(move || browser(&i2, &p2, tamper, deny));
    let cb = l.wait_for_callback(Duration::from_secs(5)).unwrap();
    h.join().unwrap();
    c.complete(&pending, &cb)
}

#[test]
fn full_flow_register_models_stream_refresh_revoke() {
    let idp = Arc::new(Mutex::new(Idp { grant_plan_scope: true, ..Default::default() }));
    let f = fake_openai(idp.clone());
    let c = ChatGpt::new(cfg(&f.base));
    let t = sign_in(&idp, &c, Registration::New, false, false).unwrap();
    assert_eq!(t.client_id.as_deref(), Some(CLIENT));
    assert_eq!(t.account.email.as_deref(), Some("me@example.com"));
    assert!(ChatGpt::plan_usage_granted(&t));
    assert_eq!(t.extra["ext_agent_host_id"], "urn:uuid:11111111-2222-4333-8444-555555555555");
    // registration authorize URL used the dynamic client and name hint
    let p = c.begin(&Registration::New, "http://127.0.0.1:1455/auth/callback").unwrap();
    assert!(p.authorize_url.contains("client_id=dynamic_agent_client") && p.authorize_url.contains("agent_name_hint=REEV"));
    // re-auth: saved client id, no name hint, hints included
    let p = c.begin(&Registration::Existing { client_id: CLIENT.into(), id_token_hint: Some("idt".into()), login_hint: Some("me@example.com".into()) }, "http://127.0.0.1:1455/auth/callback").unwrap();
    assert!(p.authorize_url.contains(&format!("client_id={CLIENT}")) && !p.authorize_url.contains("agent_name_hint") && p.authorize_url.contains("id_token_hint=idt") && p.authorize_url.contains("login_hint=me%40example.com"));
    assert!(c.begin(&Registration::New, "http://localhost:1455/auth/callback").is_err());

    // models: only visibility=list
    let models = c.list_models(&t.access_token).unwrap();
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].slug, "m-sol");
    assert_eq!(models[0].reasoning_efforts, vec!["low", "high"]);

    // inference through the sanitiser: forbidden fields stripped, system -> instructions
    let body = json!({"model":"m-sol","temperature":0.2,"max_output_tokens":10,"metadata":{},"store":true,
        "input":[{"role":"system","content":"be brief"},{"role":"user","content":"hi"}]});
    let mut seen = String::new();
    let auth = format!("Bearer {}", t.access_token);
    let r = stream_response(&c.http, &format!("{}/v1", f.base), &[("Authorization", &auth)], body.clone(), &mut |d| seen.push_str(d)).unwrap();
    assert_eq!(r.text, "Hello, world");
    assert!(r.completed);
    assert_eq!(seen, "Hello, world");

    // error classes
    let e = stream_response(&c.http, &format!("{}/v1", f.base), &[("Authorization", "Bearer limit")], body.clone(), &mut |_| {}).unwrap_err();
    assert!(matches!(e, StreamError::Sharing(SharingError::UsageLimitExceeded)));
    let e = stream_response(&c.http, &format!("{}/v1", f.base), &[("Authorization", "Bearer midfail")], body.clone(), &mut |_| {}).unwrap_err();
    assert!(matches!(e, StreamError::Sharing(SharingError::UsageLimitExceeded)));
    assert!(!SharingError::UsageLimitExceeded.retryable() && SharingError::Unavailable.retryable());
    let e = stream_response(&c.http, &format!("{}/v1", f.base), &[("Authorization", "Bearer trunc")], body, &mut |_| {}).unwrap_err();
    assert!(matches!(e, StreamError::Incomplete));

    // rotating refresh keeps client id / identity
    let t2 = c.refresh(&t).unwrap();
    assert_ne!(t2.refresh_token, t.refresh_token);
    assert_eq!(t2.account.email, t.account.email);
    assert!(t2.id_token.is_some());
    // old refresh token is now dead
    assert!(matches!(c.refresh(&t), Err(AuthError::SignInExpired(_))));
    // revoke via discovery
    c.revoke(&t2).unwrap();
    assert!(f.log.lock().unwrap().iter().any(|r| r.path == "/api/accounts/oauth/revoke" && r.form()["token_type_hint"] == "refresh_token"));
}

#[test]
fn callback_validation() {
    let idp = Arc::new(Mutex::new(Idp { grant_plan_scope: true, ..Default::default() }));
    let f = fake_openai(idp.clone());
    let c = ChatGpt::new(cfg(&f.base));
    assert!(matches!(sign_in(&idp, &c, Registration::New, true, false), Err(AuthError::State(_))));
    assert!(matches!(sign_in(&idp, &c, Registration::New, false, true), Err(AuthError::Denied(_))));
    // no token exchange happened for either
    assert!(f.log.lock().unwrap().iter().all(|r| r.path != "/api/accounts/oauth/token"));
    // re-auth callback with a different client id is rejected
    let p = c.begin(&Registration::Existing { client_id: CLIENT.into(), id_token_hint: None, login_hint: None }, "http://127.0.0.1:1455/auth/callback").unwrap();
    let cb = format!("?code=x&state={}&client_id=other", p.state);
    assert!(matches!(c.complete(&p, &cb), Err(AuthError::State(_))));
    // new registration without an issued client id (dynamic id echoed) is incomplete
    let p = c.begin(&Registration::New, "http://127.0.0.1:1455/auth/callback").unwrap();
    assert!(matches!(c.complete(&p, &format!("code=x&state={}", p.state)), Err(AuthError::State(_))));
    // pasted full URL works as input (state checked)
    assert!(matches!(c.complete(&p, "http://127.0.0.1:1455/auth/callback?code=x&state=nope&client_id=a"), Err(AuthError::State(_))));
}

#[test]
fn id_token_nonce_and_missing_plan_scope() {
    let idp = Arc::new(Mutex::new(Idp { grant_plan_scope: true, break_nonce: true, ..Default::default() }));
    let f = fake_openai(idp.clone());
    let c = ChatGpt::new(cfg(&f.base));
    assert!(matches!(sign_in(&idp, &c, Registration::New, false, false), Err(AuthError::IdToken(_))));
    {
        let mut s = idp.lock().unwrap();
        s.break_nonce = false;
        s.grant_plan_scope = false;
    }
    let t = sign_in(&idp, &c, Registration::New, false, false).unwrap();
    assert!(!ChatGpt::plan_usage_granted(&t));
}

#[test]
fn manager_refreshes_once_and_persists_rotation() {
    let idp = Arc::new(Mutex::new(Idp { grant_plan_scope: true, ..Default::default() }));
    let f = fake_openai(idp.clone());
    let c = Arc::new(ChatGpt::new(cfg(&f.base)));
    let mut t = sign_in(&idp, &c, Registration::New, false, false).unwrap();
    t.expires_at = unix_now() + 5; // inside the skew window
    let dir = std::env::temp_dir().join(format!("reev-auth-test-{}", random_token()));
    let store = Arc::new(FileTokenStore::new(&dir).unwrap());
    let m = Arc::new(AuthManager::new(store.clone()));
    m.register("chatgpt", c.clone());
    m.save("main", &t).unwrap();
    let handles: Vec<_> = (0..6).map(|_| { let m = m.clone(); std::thread::spawn(move || m.access_token("main").unwrap()) }).collect();
    let toks: Vec<String> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert!(toks.iter().all(|x| x == &toks[0]), "all callers get the same refreshed token");
    assert_ne!(toks[0], t.access_token);
    assert_eq!(idp.lock().unwrap().refresh_calls, 1, "serialized: exactly one refresh");
    // persisted with rotated refresh token, 0600
    let saved = store.load("main").unwrap().unwrap();
    assert_eq!(saved.access_token, toks[0]);
    assert_ne!(saved.refresh_token, t.refresh_token);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(dir.join("main.json")).unwrap().permissions().mode() & 0o777, 0o600);
    }
    // Debug never prints secrets
    let dbg = format!("{saved:?}");
    assert!(!dbg.contains(&saved.access_token) && !dbg.contains(saved.refresh_token.as_ref().unwrap()));
    // dead refresh token -> SignInExpired, credentials kept for the UI to show "reconnect"
    let mut s2 = saved.clone();
    s2.expires_at = unix_now() + 1;
    m.save("main", &s2).unwrap();
    idp.lock().unwrap().reject_refresh = true;
    assert!(matches!(m.load_token_set("main"), Err(AuthError::SignInExpired(_))));
    assert!(store.load("main").unwrap().is_some());
    // sign out revokes remotely and clears local
    assert!(m.sign_out("main").unwrap());
    assert!(store.load("main").unwrap().is_none());
    assert!(matches!(m.load_token_set("main"), Err(AuthError::NotSignedIn(_))));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn bad_signature_rejected() {
    let idp = Arc::new(Mutex::new(Idp { grant_plan_scope: true, ..Default::default() }));
    let f = fake_openai(idp.clone());
    let c = ChatGpt::new(cfg(&f.base));
    let good = sign_jwt(json!({"iss": f.base, "aud": CLIENT, "sub":"u", "nonce":"n", "exp": unix_now()+60}));
    let jwks = format!("{}/.well-known/jwks.json", f.base);
    assert!(reev_agent_auth::jwt::verify_id_token(&c.http, &jwks, &good, &f.base, CLIENT, Some("n")).is_ok());
    let mut parts: Vec<String> = good.split('.').map(String::from).collect();
    parts[1] = b64url(json!({"iss": f.base, "aud": CLIENT, "sub":"attacker", "nonce":"n", "exp": unix_now()+60}).to_string().as_bytes());
    assert!(reev_agent_auth::jwt::verify_id_token(&c.http, &jwks, &parts.join("."), &f.base, CLIENT, Some("n")).is_err());
    assert!(reev_agent_auth::jwt::verify_id_token(&c.http, &jwks, &good, &f.base, "other-aud", Some("n")).is_err());
    let expired = sign_jwt(json!({"iss": f.base, "aud": CLIENT, "sub":"u", "nonce":"n", "exp": 1}));
    assert!(reev_agent_auth::jwt::verify_id_token(&c.http, &jwks, &expired, &f.base, CLIENT, Some("n")).is_err());
}
