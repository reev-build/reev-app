use reev_agent_tools::mcp_client::{McpManager, McpTransport};
use reev_agent_tools::mcp_remote::*;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Mock { addr: String, token_calls: Arc<AtomicUsize>, last_auth: Arc<Mutex<Vec<String>>> }

fn rpc_reply(m: &str, id: &Value) -> Value {
    let result = match m {
        "initialize" => json!({"protocolVersion":"2025-06-18","capabilities":{},"serverInfo":{"name":"mock","version":"9"}}),
        "tools/list" => json!({"tools":[{"name":"echo","description":"Echo text","inputSchema":{"type":"object"}}]}),
        "tools/call" => json!({"content":[{"type":"text","text":"pong"}]}),
        "resources/list" => json!({"resources":[{"uri":"file:///a","name":"a"}]}),
        "resources/read" => json!({"contents":[{"uri":"file:///a","text":"hello"}]}),
        "prompts/list" => json!({"prompts":[{"name":"greet"}]}),
        "prompts/get" => json!({"messages":[{"role":"user","content":{"type":"text","text":"hi"}}]}),
        _ => return json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"no such method"}}),
    };
    json!({"jsonrpc":"2.0","id":id,"result":result})
}

fn start() -> Mock {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = format!("http://{}", l.local_addr().unwrap());
    let token_calls = Arc::new(AtomicUsize::new(0));
    let last_auth = Arc::new(Mutex::new(vec![]));
    let sse_tx: Arc<Mutex<Option<Sender<String>>>> = Arc::new(Mutex::new(None));
    let (tc, la) = (token_calls.clone(), last_auth.clone());
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (tc, la, sse_tx) = (tc.clone(), la.clone(), sse_tx.clone());
            std::thread::spawn(move || handle(s, tc, la, sse_tx));
        }
    });
    Mock { addr, token_calls, last_auth }
}

fn handle(mut s: TcpStream, tc: Arc<AtomicUsize>, la: Arc<Mutex<Vec<String>>>, sse_tx: Arc<Mutex<Option<Sender<String>>>>) {
    let mut r = BufReader::new(s.try_clone().unwrap());
    let mut first = String::new();
    r.read_line(&mut first).unwrap();
    let (method, path) = { let mut p = first.split_whitespace(); (p.next().unwrap_or("").to_string(), p.next().unwrap_or("").to_string()) };
    let (mut len, mut auth) = (0usize, String::new());
    loop {
        let mut h = String::new();
        r.read_line(&mut h).unwrap();
        let h = h.trim().to_string();
        if h.is_empty() { break }
        let lh = h.to_lowercase();
        if let Some(v) = lh.strip_prefix("content-length:") { len = v.trim().parse().unwrap() }
        if lh.starts_with("authorization:") { auth = h[14..].trim().to_string() }
    }
    let mut body = vec![0u8; len];
    r.read_exact(&mut body).unwrap();
    let body = String::from_utf8_lossy(&body).to_string();
    let send = |s: &mut TcpStream, code: &str, ct: &str, extra: &str, b: &str| {
        let _ = write!(s, "HTTP/1.1 {code}\r\nContent-Type: {ct}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len());
    };
    match (method.as_str(), path.as_str()) {
        ("POST", "/token") => {
            tc.fetch_add(1, Ordering::SeqCst);
            assert!(body.contains("grant_type=client_credentials") && body.contains("client_id=cid") && body.contains("client_secret=sec") && body.contains("scope=read%20write"), "{body}");
            send(&mut s, "200 OK", "application/json", "", &json!({"access_token":"tok","expires_in":3600}).to_string());
        }
        ("POST", p) if p == "/mcp" || p == "/secure" => {
            la.lock().unwrap().push(auth.clone());
            if p == "/secure" && auth != "Bearer tok" { return send(&mut s, "401 Unauthorized", "text/plain", "", "no"); }
            let v: Value = serde_json::from_str(&body).unwrap();
            let Some(id) = v.get("id") else { return send(&mut s, "202 Accepted", "text/plain", "", "") };
            let m = v["method"].as_str().unwrap();
            let reply = rpc_reply(m, id).to_string();
            match m {
                "initialize" => send(&mut s, "200 OK", "application/json", "Mcp-Session-Id: sess1\r\n", &reply),
                "tools/list" => send(&mut s, "200 OK", "text/event-stream", "", &format!("event: message\ndata: {{\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\"}}\n\nevent: message\ndata: {reply}\n\n")),
                _ => send(&mut s, "200 OK", "application/json", "", &reply),
            }
        }
        ("POST", "/legacy") => send(&mut s, "405 Method Not Allowed", "text/plain", "", "no"),
        ("GET", "/legacy") | ("GET", "/sse") => {
            let (tx, rx) = channel::<String>();
            *sse_tx.lock().unwrap() = Some(tx);
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\nevent: endpoint\ndata: /messages\n\n");
            let _ = s.flush();
            while let Ok(m) = rx.recv_timeout(Duration::from_secs(20)) { if write!(s, "event: message\ndata: {m}\n\n").is_err() { break } let _ = s.flush(); }
        }
        ("POST", "/messages") => {
            send(&mut s, "202 Accepted", "text/plain", "", "Accepted");
            let v: Value = serde_json::from_str(&body).unwrap();
            if let (Some(id), Some(m)) = (v.get("id"), v["method"].as_str()) {
                if let Some(tx) = sse_tx.lock().unwrap().as_ref() { let _ = tx.send(rpc_reply(m, id).to_string()); }
            }
        }
        _ => send(&mut s, "404 Not Found", "text/plain", "", "nf"),
    }
}

#[test]
fn streamable_http_full_flow() {
    let m = start();
    let c = connect_remote("mock", &json!({"type":"http","url": format!("{}/mcp", m.addr), "headers": {"X-Test":"1"}})).unwrap();
    assert_eq!(c.tools.len(), 1, "tools/list answered over SSE body, ignoring progress notifications");
    assert_eq!(c.init["serverInfo"]["name"], "mock");
    assert_eq!(c.list_resources().unwrap()[0]["uri"], "file:///a");
    assert_eq!(c.read_resource("file:///a").unwrap()["contents"][0]["text"], "hello");
    assert_eq!(c.list_prompts().unwrap()[0]["name"], "greet");
    assert_eq!(c.get_prompt("greet", json!({})).unwrap()["messages"][0]["role"], "user");
    let d = tempfile::tempdir().unwrap();
    let out = c.call_tool(&reev_agent_tools::ctx_for_tests(d.path()), "echo", json!({}), Duration::from_secs(5)).unwrap();
    assert!(format!("{out:?}").contains("pong"));
    c.close();
}

#[test]
fn sse_legacy_transport_and_fallback() {
    let m = start();
    // explicit sse
    let c = connect_remote("legacy", &json!({"type":"sse","url": format!("{}/sse", m.addr)})).unwrap();
    assert_eq!(c.tools[0].name, "echo");
    assert_eq!(c.list_prompts().unwrap().len(), 1);
    // untyped url whose POST is rejected with 405 falls back to SSE
    let c2 = connect_remote("legacy2", &json!({"url": format!("{}/legacy", m.addr)})).unwrap();
    assert_eq!(c2.tools.len(), 1);
}

#[test]
fn oauth_client_credentials_and_retry() {
    let m = start();
    let cfg = json!({"url": format!("{}/secure", m.addr), "oauth": {"tokenUrl": format!("{}/token", m.addr), "clientId":"cid", "clientSecret":"sec", "scope":"read write"}});
    let c = connect_remote("sec", &cfg).unwrap();
    assert_eq!(c.tools.len(), 1);
    assert_eq!(m.token_calls.load(Ordering::SeqCst), 1, "token cached across requests");
    assert!(m.last_auth.lock().unwrap().iter().all(|a| a == "Bearer tok"));
    // no oauth configured -> 401 surfaces as an error
    let e = connect_remote("nosec", &json!({"url": format!("{}/secure", m.addr)})).err().unwrap();
    assert!(e.contains("401"), "{e}");
}

#[test]
fn authorization_code_url_and_pkce() {
    // RFC 7636 appendix B vector
    assert_eq!(pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    let ts = TokenSource::new(OAuthConfig { token_url: "http://x/t".into(), client_id: "c".into(), scope: Some("a b".into()), grant: "authorization_code".into(), auth_url: Some("http://x/auth".into()), ..Default::default() });
    let u = ts.authorization_url("http://localhost:1/cb", "st", "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk").unwrap();
    assert!(u.starts_with("http://x/auth?response_type=code&client_id=c&redirect_uri=http%3A%2F%2Flocalhost%3A1%2Fcb&state=st&code_challenge=E9Mel") && u.contains("code_challenge_method=S256") && u.contains("scope=a%20b"), "{u}");
    assert!(ts.token().is_err(), "needs sign-in before any token exists");
    ts.set_tokens(Some("abc".into()), None, Some(Duration::from_secs(60)));
    assert_eq!(ts.token().unwrap(), "abc");
}

#[test]
fn test_server_reports_mcp_test_result() {
    let m = start();
    let ok = test_server("mock", &json!({"url": format!("{}/mcp", m.addr)}), None);
    assert_eq!(ok["success"], true);
    assert_eq!(ok["serverInfo"]["version"], "9");
    assert_eq!(ok["tools"][0]["name"], "echo");
    let bad = test_server("bad", &json!({"url": "http://127.0.0.1:1/mcp"}), None);
    assert_eq!(bad["success"], false);
    assert!(bad["error"].is_string());
    let none = test_server("x", &json!({"foo": 1}), None);
    assert_eq!(none["success"], false);
}

#[test]
fn manager_uses_remote_transport() {
    let m = start();
    let rec = reev_extensions::mcp::Record { name: "r".into(), config: json!({"url": format!("{}/mcp", m.addr)}), enabled: true, source: reev_extensions::mcp::Source::Zcode, path: "x".into() };
    let mgr = McpManager::from_records(&[rec], None);
    assert_eq!(mgr.clients().len(), 1);
    assert_eq!(mgr.tools().len(), 1);
    let _: &dyn McpTransport = &HttpTransport::new("http://x", vec![], None);
}

struct Fake;
impl SecretResolver for Fake {
    fn resolve(&self, n: &str) -> Result<String, String> { if n == "tok" { Ok("s3cret".into()) } else { Err("not found".into()) } }
}

#[test]
fn vault_references_resolve_at_connect() {
    let m = start();
    let cfg = json!({"url": format!("{}/mcp", m.addr), "headers": {"Authorization": "Bearer ${vault:tok}"}});
    let r = resolve_secrets(&cfg, &Fake).unwrap();
    assert_eq!(r["headers"]["Authorization"], "Bearer s3cret");
    // no resolver: refuses instead of sending the literal placeholder
    let e = connect_remote("x", &cfg).err().unwrap();
    assert!(e.contains("tok") && !e.contains("s3cret"), "{e}");
    // unknown reference names the reference only
    let e = resolve_secrets(&json!({"a": "${vault:nope}"}), &Fake).unwrap_err();
    assert!(e.contains("nope"));
    assert!(connect_remote_with("ok", &cfg, &Fake).is_ok());
}
