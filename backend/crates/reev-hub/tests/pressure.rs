//! `POST /api/mobile/system-pressure`: the route MainActivity fires from onTrimMemory and the thermal
//! listener. It is behind the bearer gate, it must not answer 200 while doing nothing, and it must reclaim
//! only work that is already finished.
use reev_protocol::handshake::HelloMessage;
use reev_protocol::http_routes::{HttpOptions, PRESSURE_PATH};
use reev_protocol::hub::{Hub, HubConfig};
use reev_protocol::ws::{bind_loopback, ServerConfig};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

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

fn post(addr: std::net::SocketAddr, target: &str, bearer: Option<&str>, body: &str) -> (u16, Vec<u8>) {
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    let auth = bearer.map(|t| format!("Authorization: Bearer {t}\r\n")).unwrap_or_default();
    write!(
        s,
        "POST {target} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        addr.port(),
        body.len()
    )
    .unwrap();
    let mut raw = vec![];
    s.read_to_end(&mut raw).unwrap();
    let i = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&raw[..i]).to_ascii_lowercase();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    (status, raw[i + 4..].to_vec())
}

#[tokio::test]
async fn pressure_route_reports_the_level_and_what_it_freed() {
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    let s = seen.clone();
    let mut opts = HttpOptions::default();
    opts.pressure = Some(Arc::new(move |level: &str| {
        s.lock().unwrap().push(level.to_string());
        (2, 8192)
    }));
    let addr = start(opts).await;

    // the device's own call: bearer attached, level carried through
    let (status, body) = tokio::task::spawn_blocking(move || {
        post(addr, PRESSURE_PATH, Some(TOKEN), r#"{"level":"running_critical"}"#)
    })
    .await
    .unwrap();
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let v: serde_json::Value = serde_json::from_slice(&body).expect("json body");
    assert_eq!(v["ok"], serde_json::json!(true));
    assert_eq!(v["level"], serde_json::json!("running_critical"));
    assert_eq!(v["reclaimed"], serde_json::json!(2));
    assert_eq!(v["memoryReleased"], serde_json::json!(true));
    assert_eq!(seen.lock().unwrap().as_slice(), ["running_critical".to_string()]);

    // an unknown level is treated as running_low, never passed through
    let (status, body) = tokio::task::spawn_blocking(move || {
        post(addr, PRESSURE_PATH, Some(TOKEN), r#"{"level":"panic"}"#)
    })
    .await
    .unwrap();
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(v["level"], serde_json::json!("running_low"));
    assert_eq!(seen.lock().unwrap().last().map(String::as_str), Some("running_low"));

    // the gate still applies to the pressure route
    let (status, _) = tokio::task::spawn_blocking(move || post(addr, PRESSURE_PATH, None, r#"{"level":"running_low"}"#))
        .await
        .unwrap();
    assert_eq!(status, 401, "pressure must not be reachable without the bearer");

    // and POST is still refused everywhere else
    let (status, _) = tokio::task::spawn_blocking(move || post(addr, "/api/v1/workspace-html", Some(TOKEN), "{}"))
        .await
        .unwrap();
    assert_eq!(status, 405);
}

#[tokio::test]
async fn pressure_route_says_so_when_nothing_is_wired() {
    // No sink: 503, not a 200 that hides the fact that nothing was released.
    let addr = start(HttpOptions::default()).await;
    let (status, body) = tokio::task::spawn_blocking(move || post(addr, PRESSURE_PATH, Some(TOKEN), r#"{"level":"running_low"}"#))
        .await
        .unwrap();
    assert_eq!(status, 503, "{}", String::from_utf8_lossy(&body));
}

#[tokio::test]
async fn pressure_route_reclaims_a_finished_job_through_the_real_sink() {
    use reev_agent_tools::bash::Jobs;
    let mut opts = HttpOptions::default();
    opts.pressure = Some(Arc::new(|level: &str| {
        let age = match level {
            "running_critical" | "thermal_severe" => std::time::Duration::ZERO,
            _ => std::time::Duration::from_secs(600),
        };
        Jobs::shared().reclaim_finished(age)
    }));
    let addr = start(opts).await;

    // a background job that has already exited and holds output
    let jobs = Jobs::shared();
    let ctx = reev_agent_tools::ctx_for_tests(std::path::Path::new("/tmp"));
    let r = reev_agent_tools::Registry::with_builtin();
    let o = r.execute(
        &ctx,
        "Bash",
        serde_json::json!({"command":"echo pressure-reclaim-me","run_in_background":true}),
    );
    let id = o.meta.get("backgroundTaskId").and_then(|v| v.as_str()).unwrap_or("").to_string();
    assert!(!id.is_empty(), "{}", o.text);
    let mut done = false;
    for _ in 0..200 {
        if jobs.tail(&id, 4096).map(|t| !t.running).unwrap_or(false) {
            done = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert!(done, "background job never finished");

    let (status, body) = tokio::task::spawn_blocking(move || {
        post(addr, PRESSURE_PATH, Some(TOKEN), r#"{"level":"running_critical"}"#)
    })
    .await
    .unwrap();
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(v["reclaimed"].as_u64().unwrap() >= 1, "nothing reclaimed: {v}");
    assert!(v["bytesReleased"].as_u64().unwrap() > 0, "reclaim freed no bytes: {v}");
    assert!(jobs.tail(&id, 4096).is_none(), "the finished job should be gone");
}
