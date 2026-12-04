#![cfg(feature = "ws")]
//! HTTP preview routes on the hub port, over a real loopback socket.
use reev_protocol::handshake::HelloMessage;
use reev_protocol::http_routes::HttpOptions;
use reev_protocol::hub::{Hub, HubConfig};
use reev_protocol::ws::{bind_loopback, ServerConfig};
use std::io::{Read, Write};
use std::sync::Arc;

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

async fn start(opts: HttpOptions) -> std::net::SocketAddr {
    let (l, addr) = bind_loopback().await.unwrap();
    let server = ServerConfig {
        token: Arc::new(TOKEN.into()),
        allowed_origins: vec![],
        allow_missing_origin: true,
        allowed_hosts: vec![format!("127.0.0.1:{}", addr.port())],
        host_caps: HelloMessage::mobile_default_capabilities(),
        auth_rate: None,
    };
    let mut cfg = HubConfig::new(server);
    cfg.http = Some(opts);
    let hub = Hub::new(cfg);
    tokio::spawn(async move { hub.serve(l).await });
    addr
}

/// Raw GET; returns (status, lowercased headers, body).
fn get(addr: std::net::SocketAddr, target: &str, auth: bool) -> (u16, String, Vec<u8>) {
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    let a = if auth { format!("Authorization: Bearer {TOKEN}\r\n") } else { String::new() };
    write!(s, "GET {target} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{a}\r\n", addr.port()).unwrap();
    let mut raw = vec![];
    s.read_to_end(&mut raw).unwrap();
    let i = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&raw[..i]).to_ascii_lowercase();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    (status, head, raw[i + 4..].to_vec())
}
fn enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    tokio::task::spawn_blocking(f).await.unwrap()
}

#[tokio::test]
async fn workspace_html_serves_guards_and_caches() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("ws");
    std::fs::create_dir_all(&root).unwrap();
    let page = root.join("p.html");
    std::fs::write(&page, "<h1>chart</h1>").unwrap();
    std::fs::write(root.join("c.json"), "{}").unwrap();
    let addr = start(HttpOptions { roots: vec![root.clone()], cache_dir: Some(t.path().join("data")), ..Default::default() }).await;
    let (p, c, o) = (page.display().to_string(), root.join("c.json").display().to_string(), root.display().to_string());
    blocking(move || {
        let r = get(addr, &format!("/api/v1/workspace-html?path={}", enc(&p)), true);
        assert_eq!(r.0, 200);
        assert!(r.1.contains("content-type: text/html"));
        assert_eq!(r.2, b"<h1>chart</h1>", "served as is, no injection");
        // auth is required
        assert_eq!(get(addr, &format!("/api/v1/workspace-html?path={}", enc(&p)), false).0, 401);
        // guards
        assert_eq!(get(addr, "/api/v1/workspace-html", true).0, 400);
        assert_eq!(get(addr, &format!("/api/v1/workspace-html?path={}", enc("/etc/passwd")), true).0, 403);
        assert_eq!(get(addr, &format!("/api/v1/workspace-html?path={}", enc(&c)), true).0, 403, "non-html");
        let esc = format!("{o}/../outside.html");
        assert_eq!(get(addr, &format!("/api/v1/workspace-html?path={}", enc(&esc)), true).0, 403, "dot-dot escape");
        assert_eq!(get(addr, "/nope", true).0, 404);
        // file removed: stale copy from the artifact cache
        std::fs::remove_file(&p).unwrap();
        let r = get(addr, &format!("/api/v1/workspace-html?path={}", enc(&p)), true);
        assert_eq!(r.0, 200);
        assert!(r.1.contains("x-reev-artifact-stale: 1"));
        assert_eq!(r.2, b"<h1>chart</h1>");
        // never cached and missing: friendly page, never raw JSON
        let missing = format!("{o}/gone.html");
        let r = get(addr, &format!("/api/v1/workspace-html?path={}", enc(&missing)), true);
        assert_eq!(r.0, 200);
        assert!(String::from_utf8_lossy(&r.2).contains("Preview unavailable"));
    })
    .await;
}

fn upstream(responses: Vec<(&'static str, String)>) -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for (ctype, body) in responses {
            let (mut s, _) = l.accept().unwrap();
            let mut b = [0u8; 2048];
            let _ = s.read(&mut b);
            let (status_line, extra) = if ctype.starts_with("redirect:") {
                ("302 Found".to_string(), format!("location: {}\r\n", ctype.strip_prefix("redirect:").unwrap()))
            } else {
                ("200 OK".to_string(), format!("content-type: {ctype}\r\nx-frame-options: DENY\r\ncontent-security-policy: frame-ancestors 'none'\r\n"))
            };
            let _ = write!(s, "HTTP/1.1 {status_line}\r\n{extra}content-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
        }
    });
    port
}

#[tokio::test]
async fn webview_proxy_rewrites_and_blocks() {
    let addr = start(HttpOptions { allow_private_hosts: true, ..Default::default() }).await;
    let guarded = start(HttpOptions::default()).await;
    let page = "<html><head><title>x</title></head><body><a href=\"https://example.com/a?b=1\">l</a><a href=\"/rel\">r</a></body></html>".to_string();
    let port = upstream(vec![("text/html; charset=utf-8", page), ("image/png", "PNGDATA".into())]);
    blocking(move || {
        let u = format!("http://127.0.0.1:{port}/p");
        let r = get(addr, &format!("/api/v1/webview-proxy?u={}", enc(&u)), true);
        assert_eq!(r.0, 200);
        let body = String::from_utf8(r.2).unwrap();
        assert!(!r.1.contains("x-frame-options") && !r.1.contains("content-security-policy"), "framing headers dropped: {}", r.1);
        assert!(body.contains(&format!("<head><base href=\"{u}\">")), "{body}");
        assert!(body.contains(&format!("/api/v1/webview-proxy?u={}", enc("https://example.com/a?b=1"))), "{body}");
        assert!(body.contains("href=\"/rel\""), "relative links stay for <base>");
        assert!(r.1.contains("x-reev-proxy-final-url"));
        // non-html passes through
        let r = get(addr, &format!("/api/v1/webview-proxy?u={}", enc(&format!("http://127.0.0.1:{port}/i.png"))), true);
        assert_eq!((r.0, r.2.as_slice()), (200, &b"PNGDATA"[..]));
        assert!(r.1.contains("content-type: image/png"));
        // input validation + SSRF guards (default options)
        assert_eq!(get(guarded, "/api/v1/webview-proxy?u=nope", true).0, 400);
        assert_eq!(get(guarded, &format!("/api/v1/webview-proxy?u={}", enc("ftp://example.com/x")), true).0, 400);
        for h in ["http://localhost/", "http://127.0.0.1:1/", "http://10.0.0.5/", "http://192.168.1.1/", "http://169.254.169.254/", "http://172.16.0.1/", "http://printer.local/", "http://[::1]/", "http://[::ffff:127.0.0.1]/", "http://[::ffff:7f00:1]/", "http://[::ffff:169.254.169.254]/", "http://[::ffff:c0a8:101]/"] {
            assert_eq!(get(guarded, &format!("/api/v1/webview-proxy?u={}", enc(h)), true).0, 403, "{h}");
        }
        assert_eq!(get(guarded, &format!("/api/v1/webview-proxy?u={}", enc("http://127.0.0.1:1/")), false).0, 401);
    })
    .await;
}

#[tokio::test]
async fn webview_proxy_dead_upstream_is_502() {
    let addr = start(HttpOptions::default()).await;
    blocking(move || {
        // public name that resolves nowhere: 502 with detail
        let r = get(addr, &format!("/api/v1/webview-proxy?u={}", enc("http://nonexistent.invalid/")), true);
        assert_eq!(r.0, 502, "{}", String::from_utf8_lossy(&r.2));
        assert!(String::from_utf8_lossy(&r.2).contains("upstream fetch failed") || String::from_utf8_lossy(&r.2).contains("error"));
    })
    .await;
}

#[tokio::test]
async fn workspace_html_rejects_oversize_and_symlink_escape() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("ws");
    let outside = t.path().join("outside");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    // oversized file inside the root: bounded read rejects it
    let big = root.join("big.html");
    std::fs::write(&big, vec![b'x'; 8 * 1024 * 1024 + 1]).unwrap();
    // symlink inside the root pointing at an .html file outside it
    let secret = outside.join("secret.html");
    std::fs::write(&secret, "<h1>secret</h1>").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&secret, root.join("link.html")).unwrap();
    let addr = start(HttpOptions { roots: vec![root.clone()], cache_dir: None, ..Default::default() }).await;
    let bigp = big.display().to_string();
    let linkp = root.join("link.html").display().to_string();
    blocking(move || {
        let r = get(addr, &format!("/api/v1/workspace-html?path={}", enc(&bigp)), true);
        assert_eq!(r.0, 200, "oversize degrades to the friendly page, not a crash");
        assert!(String::from_utf8_lossy(&r.2).contains("Preview unavailable"));
        #[cfg(unix)]
        {
            let r = get(addr, &format!("/api/v1/workspace-html?path={}", enc(&linkp)), true);
            assert_eq!(r.0, 403, "symlink target outside the root is refused");
        }
    })
    .await;
}

#[test]
fn dynamic_roots_allow_html_paths() {
    use reev_protocol::http_routes::{is_allowed_html_path, HttpOptions};
    let d = std::env::temp_dir().join(format!("dyn-html-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join("a.html");
    std::fs::write(&f, "<p>x</p>").unwrap();
    let none = HttpOptions::default();
    assert!(!is_allowed_html_path(f.to_str().unwrap(), &none));
    let root = d.clone();
    let o = HttpOptions { dyn_roots: Some(std::sync::Arc::new(move || vec![root.clone()])), ..Default::default() };
    assert!(is_allowed_html_path(f.to_str().unwrap(), &o));
}

/// Raw request with an arbitrary method and a body; returns (status, body text).
fn send_method(addr: std::net::SocketAddr, method: &str, target: &str, body: &str, auth: bool) -> (u16, String) {
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    let a = if auth { format!("Authorization: Bearer {TOKEN}\r\n") } else { String::new() };
    write!(
        s,
        "{method} {target} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{a}content-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
        addr.port(),
        body.len()
    )
    .unwrap();
    let mut raw = vec![];
    s.read_to_end(&mut raw).unwrap();
    let i = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&raw[..i]).to_ascii_lowercase();
    (head.split(' ').nth(1).unwrap().parse().unwrap(), String::from_utf8_lossy(&raw[i + 4..]).to_string())
}

/// `HttpOptions::api`: host-added `POST`/`PUT` routes get the request body, behind the same bearer
/// gate as the rest of `/api/*`, and every path the hook does not claim keeps its old answer.
#[tokio::test]
async fn host_api_routes_take_a_body_behind_the_same_auth() {
    let api: Arc<dyn Fn(&str, &str, &[u8]) -> Option<(u16, serde_json::Value)> + Send + Sync> = Arc::new(|m, p, b| {
        (p == "/api/v1/echo" && (m == "POST" || m == "PUT")).then(|| (200, serde_json::json!({"method": m, "len": b.len(), "echo": String::from_utf8_lossy(b)})))
    });
    let addr = start(HttpOptions { api: Some(api), ..Default::default() }).await;
    blocking(move || {
        let (c, b) = send_method(addr, "POST", "/api/v1/echo?x=1", "{\"a\":1}", true);
        assert_eq!(c, 200);
        let v: serde_json::Value = serde_json::from_str(&b).unwrap();
        assert_eq!((v["method"].as_str(), v["len"].as_u64(), v["echo"].as_str()), (Some("POST"), Some(7), Some("{\"a\":1}")));
        assert_eq!(send_method(addr, "PUT", "/api/v1/echo", "{}", true).0, 200, "PUT reaches the hook");
        assert_eq!(send_method(addr, "POST", "/api/v1/echo", "{}", false).0, 401, "no bearer, no route");
        assert_eq!(send_method(addr, "GET", "/api/v1/echo", "", true).0, 404, "unclaimed requests fall through");
        assert_eq!(send_method(addr, "DELETE", "/api/v1/echo", "", true).0, 405, "other methods stay refused");
    })
    .await;
}

/// Staged web UI: `/` and client routes answer without a credential, `/api/*` and `/ws` never fall back to it,
/// escapes are refused, and with no `static_root` nothing changes.
#[tokio::test]
async fn static_ui_serves_without_a_credential_and_keeps_api_gated() {
    let t = tempfile::tempdir().unwrap();
    let web = t.path().join("web");
    std::fs::create_dir_all(web.join("assets")).unwrap();
    std::fs::write(web.join("index.html"), "<title>reev</title>").unwrap();
    std::fs::write(web.join("assets/app.js"), "console.log(1)").unwrap();
    std::fs::write(t.path().join("secret.txt"), "secret").unwrap();
    let addr = start(HttpOptions { static_root: Some(web.clone()), ..Default::default() }).await;
    let bare = start(HttpOptions::default()).await;
    blocking(move || {
        let (c, h, b) = get(addr, "/", false);
        assert_eq!((c, b.as_slice()), (200, b"<title>reev</title>".as_slice()));
        assert!(h.contains("text/html") && h.contains("no-cache"), "{h}");
        let (c, h, b) = get(addr, "/assets/app.js", false);
        assert_eq!((c, b.as_slice()), (200, b"console.log(1)".as_slice()));
        assert!(h.contains("text/javascript") && h.contains("immutable"), "{h}");
        let (c, _, b) = get(addr, "/session/abc", false);
        assert_eq!((c, b.as_slice()), (200, b"<title>reev</title>".as_slice()), "SPA fallback");
        assert_eq!(get(addr, "/api/v1/unknown", false).0, 401, "api stays behind the bearer");
        assert_eq!(get(addr, "/api/v1/unknown", true).0, 404, "api never falls back to index");
        for p in ["/../secret.txt", "/%2e%2e/secret.txt", "/assets/../../secret.txt"] {
            let (c, _, b) = get(addr, p, false);
            assert!(!String::from_utf8_lossy(&b).contains("secret") || p.is_empty(), "{p}");
            assert!(c == 200 || c == 404 || c == 401, "{p} {c}");
        }
        // nothing configured: unchanged, gated 401 without a bearer
        assert_eq!(get(bare, "/", false).0, 401);
    })
    .await;
}

/// `POST /api/mobile/runtime/ensure`: bearer-gated, reports the probe (alive when none is wired), GET is refused.
#[tokio::test]
async fn runtime_ensure_reports_liveness_behind_the_gate() {
    let up = start(HttpOptions::default()).await;
    let down = start(HttpOptions { runtime_ensure: Some(Arc::new(|| false)), ..Default::default() }).await;
    blocking(move || {
        let (c, b) = send_method(up, "POST", "/api/mobile/runtime/ensure", "{}", true);
        let v: serde_json::Value = serde_json::from_str(&b).unwrap();
        assert_eq!((c, v["ok"].as_bool(), v["alive"].as_bool()), (200, Some(true), Some(true)));
        assert!(v["serverPid"].as_u64().is_some());
        let (c, b) = send_method(down, "POST", "/api/mobile/runtime/ensure", "{}", true);
        assert_eq!(c, 200);
        assert_eq!(serde_json::from_str::<serde_json::Value>(&b).unwrap()["alive"], false);
        assert_eq!(send_method(up, "POST", "/api/mobile/runtime/ensure", "{}", false).0, 401);
        assert_eq!(send_method(up, "GET", "/api/mobile/runtime/ensure", "", true).0, 404);
    })
    .await;
}

/// `POST /api/mobile/power-settings` and `/notify-visibility`: bearer-gated, input is bounded and defaults hold.
#[tokio::test]
async fn power_settings_and_notify_visibility_validate_their_input() {
    let a = start(HttpOptions::default()).await;
    blocking(move || {
        let j = |b: String| serde_json::from_str::<serde_json::Value>(&b).unwrap();
        let (c, b) = send_method(a, "POST", "/api/mobile/power-settings", r#"{"powerMode":"saver","turnNotifications":false}"#, true);
        assert_eq!((c, j(b)), (200, serde_json::json!({"ok": true, "powerMode": "saver", "turnNotifications": false})));
        let (_, b) = send_method(a, "POST", "/api/mobile/power-settings", r#"{"powerMode":"turbo"}"#, true);
        assert_eq!(j(b), serde_json::json!({"ok": true, "powerMode": "balanced", "turnNotifications": true}));
        let (_, b) = send_method(a, "POST", "/api/mobile/power-settings", "not json", true);
        assert_eq!(j(b)["powerMode"], "balanced");
        let (_, b) = send_method(a, "POST", "/api/mobile/notify-visibility", r#"{"sessionId":"s1"}"#, true);
        assert_eq!(j(b), serde_json::json!({"ok": true, "sessionId": "s1"}));
        let long = format!(r#"{{"sessionId":"{}"}}"#, "x".repeat(200));
        let (_, b) = send_method(a, "POST", "/api/mobile/notify-visibility", &long, true);
        assert_eq!(j(b)["sessionId"], serde_json::Value::Null);
        assert_eq!(send_method(a, "POST", "/api/mobile/power-settings", "{}", false).0, 401);
    })
    .await;
}

/// plugin-install-progress (idle without a file, the CLI's file when present), office-preview (guards + honest
/// "unavailable" page, never a fake render) and plugin-sandbox (always 404). All stay behind the bearer.
#[tokio::test]
async fn plugin_progress_office_preview_and_sandbox_routes() {
    let t = tempfile::tempdir().unwrap();
    let ws = t.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::write(ws.join("a.docx"), "x").unwrap();
    std::fs::write(t.path().join("out.docx"), "x").unwrap();
    let addr = start(HttpOptions { roots: vec![ws.clone()], cache_dir: Some(t.path().join("cache")), ..Default::default() }).await;
    let (wsp, outp) = (ws.join("a.docx").to_string_lossy().into_owned(), t.path().join("out.docx").to_string_lossy().into_owned());
    blocking(move || {
        let (c, _, b) = get(addr, "/api/v1/plugin-install-progress", true);
        assert_eq!((c, String::from_utf8_lossy(&b).contains("idle")), (200, true));
        let dir = std::path::Path::new(&outp).parent().unwrap().join("cache/cli/plugins");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("install-progress.json"), r#"{"phase":"downloading","pct":40}"#).unwrap();
        let (_, _, b) = get(addr, "/api/v1/plugin-install-progress", true);
        assert!(String::from_utf8_lossy(&b).contains("downloading"));
        assert_eq!(get(addr, "/api/v1/plugin-install-progress", false).0, 401);
        let (c, h, b) = get(addr, &format!("/api/v1/office-preview?path={}", enc(&wsp)), true);
        assert!(c == 200 && h.contains("text/html") && String::from_utf8_lossy(&b).contains("unavailable"));
        assert_eq!(get(addr, &format!("/api/v1/office-preview?path={}", enc(&outp)), true).0, 403, "outside roots");
        assert_eq!(get(addr, &format!("/api/v1/office-preview?path={}", enc("/x/a.txt")), true).0, 400, "not an office file");
        assert_eq!(get(addr, "/api/v1/office-preview", true).0, 400);
        assert_eq!(get(addr, "/api/v1/plugin-sandbox/abc", true).0, 404);
        assert_eq!(get(addr, "/api/v1/plugin-sandbox/abc", false).0, 401);
    })
    .await;
}

/// `/api/v1/preview-open` publishes to open `preview-events` streams, and the stream is still a `/api/*` route:
/// no bearer is a plain 401, not an open connection.
#[tokio::test]
async fn preview_open_fans_out_to_the_event_stream() {
    let t = tempfile::tempdir().unwrap();
    let ws = t.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    let page = ws.join("p.html");
    std::fs::write(&page, "<h1>hi</h1>").unwrap();
    let addr = start(HttpOptions { roots: vec![ws], ..Default::default() }).await;
    let p = page.display().to_string();
    blocking(move || {
        assert_eq!(send_method(addr, "GET", "/api/v1/preview-events", "", false).0, 401, "the stream is gated");
        assert_eq!(send_method(addr, "GET", "/api/v1/preview-open", "", true).0, 405, "GET does not publish");
        let mut s = std::net::TcpStream::connect(addr).unwrap();
        s.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
        write!(s, "GET /api/v1/preview-events HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {TOKEN}\r\n\r\n", addr.port()).unwrap();
        let mut buf = vec![0u8; 4096];
        let n = s.read(&mut buf).unwrap();
        let head = String::from_utf8_lossy(&buf[..n]).to_string();
        assert!(head.contains("200 OK") && head.contains("text/event-stream") && head.contains(": connected"), "{head}");
        // The subscriber registers just after the stream head is written, so retry until it is counted.
        let body = serde_json::json!({"path": p, "title": "chart"}).to_string();
        let mut listeners = 0;
        for _ in 0..50 {
            let (c, b) = send_method(addr, "POST", "/api/v1/preview-open", &body, true);
            assert_eq!(c, 200, "{b}");
            listeners = serde_json::from_str::<serde_json::Value>(&b).unwrap()["listeners"].as_u64().unwrap();
            if listeners > 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(listeners, 1, "one open stream");
        let mut frames = String::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !frames.contains("data:") && std::time::Instant::now() < deadline {
            let n = s.read(&mut buf).unwrap();
            frames.push_str(&String::from_utf8_lossy(&buf[..n]));
        }
        assert!(frames.contains("\"title\":\"chart\""), "{frames}");
        assert_eq!(send_method(addr, "POST", "/api/v1/preview-open", "{\"path\":\"/nope/missing.pdf\"}", true).0, 404);
        assert_eq!(send_method(addr, "POST", "/api/v1/preview-open", "{}", true).0, 400);
        assert_eq!(send_method(addr, "POST", "/api/v1/preview-open", &body, false).0, 401);
    })
    .await;
}
