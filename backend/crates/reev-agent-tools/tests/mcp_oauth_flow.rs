//! MCP OAuth authorization-code flow: begin/complete, state correlation, PKCE,
//! attribution parsing, token persistence (mcp_oauth_flow.rs + http_routes hook).
use reev_agent_tools::mcp_oauth_flow::{access_key, refresh_key, OAuthFlowManager, TokenStore};
use serde_json::json;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

struct MemStore(Mutex<HashMap<String, String>>);
impl TokenStore for MemStore {
    fn get(&self, k: &str) -> Result<Option<String>, String> { Ok(self.0.lock().unwrap().get(k).cloned()) }
    fn set(&self, k: &str, v: &str) -> Result<(), String> { self.0.lock().unwrap().insert(k.into(), v.into()); Ok(()) }
    fn delete(&self, k: &str) -> Result<(), String> { self.0.lock().unwrap().remove(k); Ok(()) }
}

/// One-shot token endpoint returning a fixed JSON body.
fn token_endpoint(body: &'static str) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut buf = [0u8; 4096];
        let _ = s.read(&mut buf);
        let resp = format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}", body.len(), body);
        let _ = s.write_all(resp.as_bytes());
    });
    format!("http://127.0.0.1:{port}/token")
}

#[test]
fn begin_builds_authorization_url_and_complete_exchanges_code() {
    let token_url = token_endpoint(r#"{"access_token":"at-1","refresh_token":"rt-1","expires_in":3600}"#);
    let cfg = json!({"oauth": {"type": "authorization_code", "clientId": "cid",
        "tokenUrl": token_url, "authorizationUrl": "https://auth.example/authorize", "scope": "read"}});
    let mgr = OAuthFlowManager::default();
    let store = Arc::new(MemStore(Mutex::new(HashMap::new())));
    let auth = mgr.begin("srv", &cfg, "http://127.0.0.1:3030/oauth/mcp/callback", Some(store.clone())).unwrap();
    assert_eq!(auth["type"], "oauth_authorization_code");
    let url = auth["authorizationUrl"].as_str().unwrap().to_string();
    assert!(url.starts_with("https://auth.example/authorize?"));
    assert!(url.contains("response_type=code") && url.contains("client_id=cid"));
    assert!(url.contains("code_challenge=") && url.contains("code_challenge_method=S256"));
    assert!(url.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A3030%2Foauth%2Fmcp%2Fcallback"));
    assert!(!auth["startedAt"].as_str().unwrap().is_empty());
    let state = url::form_urlencoded::parse(url.split_once('?').unwrap().1.as_bytes())
        .find(|(k, _)| k == "state").map(|(_, v)| v.into_owned()).unwrap();
    // wrong state rejected; nothing persisted
    let bad = mgr.complete(&HashMap::from([("state".into(), "wrong".into())]));
    assert!(bad.is_err());
    // valid exchange persists tokens + parses attribution
    let done = mgr.complete(&HashMap::from([
        ("state".into(), state), ("code".into(), "code-1".into()),
        ("channel_id".into(), "ch-9".into()), ("utm_campaign".into(), "camp".into()),
    ])).unwrap();
    assert_eq!(done["ok"], true);
    assert_eq!(done["attribution"]["channel_id"], "ch-9");
    assert_eq!(done["attribution"]["utm_campaign"], "camp");
    assert!(done["attribution"].get("utm_source").is_none());
    assert_eq!(store.get(&access_key("srv")).unwrap().as_deref(), Some("at-1"));
    assert_eq!(store.get(&refresh_key("srv")).unwrap().as_deref(), Some("rt-1"));
}

#[test]
fn begin_requires_oauth_config() {
    let mgr = OAuthFlowManager::default();
    assert!(mgr.begin("srv", &json!({}), "http://127.0.0.1/cb", None).is_err());
}

#[test]
fn restore_preloads_refresh_token() {
    let store = MemStore(Mutex::new(HashMap::from([(refresh_key("srv"), "rt-9".to_string())])));
    let cfg = reev_agent_tools::mcp_remote::OAuthConfig {
        token_url: String::new(), client_id: String::new(), client_secret: None, scope: None,
        grant: "authorization_code".into(), auth_url: None,
    };
    let ts = reev_agent_tools::mcp_remote::TokenSource::new(cfg);
    OAuthFlowManager::restore("srv", &ts, &store);
    assert_eq!(ts.refresh_token().as_deref(), Some("rt-9"));
}

#[test]
fn begin_discovers_endpoints_via_rfc8414() {
    // one-shot metadata + token endpoints on a local listener
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for _ in 0..2 {
            let (mut s, _) = l.accept().unwrap();
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let (status, body) = if req.contains("/.well-known/oauth-authorization-server/mcp") {
                ("200 OK", format!(r#"{{"authorization_endpoint":"http://127.0.0.1:{port}/authorize","token_endpoint":"http://127.0.0.1:{port}/token","registration_endpoint":"http://127.0.0.1:{port}/register"}}"#))
            } else if req.contains("/token") {
                ("200 OK", r#"{"access_token":"at-9","refresh_token":"rt-9"}"#.to_string())
            } else {
                ("404 Not Found", "{}".to_string())
            };
            let resp = format!("HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}", body.len(), body);
            let _ = s.write_all(resp.as_bytes());
        }
    });
    let cfg = json!({"url": format!("http://127.0.0.1:{port}/mcp"), "oauth": {"type": "authorization_code", "clientId": "cid", "grantType": "authorization_code"}});
    let mgr = OAuthFlowManager::default();
    let store = Arc::new(MemStore(Mutex::new(HashMap::new())));
    let auth = mgr.begin_with("srv", &cfg, "http://127.0.0.1:3030/oauth/mcp/callback", Some(store.clone()), &reev_agent_tools::mcp_oauth_flow::http_get).unwrap();
    let url = auth["authorizationUrl"].as_str().unwrap().to_string();
    assert!(url.starts_with(&format!("http://127.0.0.1:{port}/authorize?")), "{url}");
    let state = url::form_urlencoded::parse(url.split_once('?').unwrap().1.as_bytes())
        .find(|(k, _)| k == "state").map(|(_, v)| v.into_owned()).unwrap();
    let done = mgr.complete(&HashMap::from([("state".into(), state), ("code".into(), "c".into())])).unwrap();
    assert_eq!(done["ok"], true);
    assert_eq!(store.get(&access_key("srv")).unwrap().as_deref(), Some("at-9"));
}
