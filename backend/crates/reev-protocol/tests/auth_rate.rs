#![cfg(feature = "ws")]
//! F10: per-peer exponential backoff on failed hub-token auth.
use reev_protocol::auth_rate::AuthRateLimiter;
use reev_protocol::handshake::HelloMessage;
use reev_protocol::ws::{check_upgrade_dev, ServerConfig};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio_tungstenite::tungstenite::http::Request;

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn cfg(rl: Option<Arc<AuthRateLimiter>>) -> ServerConfig {
    ServerConfig {
        token: Arc::new(TOKEN.into()),
        allowed_origins: vec![],
        allow_missing_origin: true,
        allowed_hosts: vec!["h".into()],
        host_caps: HelloMessage::mobile_default_capabilities(),
        auth_rate: rl,
    }
}
fn req(auth: Option<&str>) -> Request<()> {
    let mut b = Request::builder().method("GET").uri("/").header("host", "h");
    if let Some(a) = auth {
        b = b.header("authorization", format!("Bearer {a}"));
    }
    b.body(()).unwrap()
}

#[test]
fn backoff_doubles_and_caps() {
    let now = Arc::new(Mutex::new(Instant::now()));
    let n = now.clone();
    let rl = AuthRateLimiter::with_clock(Duration::from_secs(1), Duration::from_secs(60), 8, Box::new(move || *n.lock().unwrap()));
    assert!(rl.admit("p"));
    for (i, expect) in [1u64, 2, 4, 8, 16, 32, 60, 60].iter().enumerate() {
        rl.record_failure("p");
        assert!(!rl.admit("p"), "failure {} must block", i + 1);
        *now.lock().unwrap() += Duration::from_secs(*expect);
        // one second early: still blocked (except we advanced exactly the penalty)
        assert!(rl.admit("p"), "after {}s the penalty has expired", expect);
    }
    // a success clears the penalty
    rl.record_failure("p");
    rl.record_success("p");
    assert!(rl.admit("p"));
    assert_eq!(rl.tracked(), 0);
}

#[test]
fn memory_is_bounded_and_peers_are_independent() {
    let rl = AuthRateLimiter::with(Duration::from_secs(1), Duration::from_secs(60), 4);
    for i in 0..40 {
        rl.record_failure(&format!("peer-{i}"));
    }
    assert!(rl.tracked() <= 4, "map never exceeds the cap");
    // an unknown peer is admitted even when the map is full of offenders
    assert!(rl.admit("fresh-peer"));
}

#[test]
fn for_bind_defaults_on_only_off_loopback() {
    assert!(AuthRateLimiter::for_bind(&"127.0.0.1:8080".parse().unwrap()).is_none());
    assert!(AuthRateLimiter::for_bind(&"[::1]:8080".parse().unwrap()).is_none());
    assert!(AuthRateLimiter::for_bind(&"0.0.0.0:8080".parse().unwrap()).is_some());
    assert!(AuthRateLimiter::for_bind(&"192.168.1.5:8080".parse().unwrap()).is_some());
}

#[test]
fn upgrade_gate_limits_wrong_hub_tokens() {
    let now = Arc::new(Mutex::new(Instant::now()));
    let n = now.clone();
    let rl = Arc::new(AuthRateLimiter::with_clock(Duration::from_secs(1), Duration::from_secs(60), 8, Box::new(move || *n.lock().unwrap())));
    let c = cfg(Some(rl));
    let wrong = req(Some("wrong"));
    assert_eq!(check_upgrade_dev(&wrong, &c, None, "p1").unwrap_err(), 401);
    assert_eq!(check_upgrade_dev(&wrong, &c, None, "p1").unwrap_err(), 429, "second attempt inside the penalty is refused");
    // a different peer is unaffected
    assert_eq!(check_upgrade_dev(&wrong, &c, None, "p2").unwrap_err(), 401);
    // the penalty expires
    *now.lock().unwrap() += Duration::from_secs(2);
    assert_eq!(check_upgrade_dev(&wrong, &c, None, "p1").unwrap_err(), 401);
    // success is admitted and clears the record
    *now.lock().unwrap() += Duration::from_secs(4);
    assert!(check_upgrade_dev(&req(Some(TOKEN)), &c, None, "p1").is_ok());
    assert_eq!(check_upgrade_dev(&wrong, &c, None, "p1").unwrap_err(), 401, "clean slate after success");
    // missing bearer is never tracked
    assert_eq!(check_upgrade_dev(&req(None), &c, None, "p3").unwrap_err(), 401);
    assert_eq!(check_upgrade_dev(&req(None), &c, None, "p3").unwrap_err(), 401);
    // disabled limiter changes nothing
    let c2 = cfg(None);
    assert_eq!(check_upgrade_dev(&wrong, &c2, None, "p1").unwrap_err(), 401);
    assert_eq!(check_upgrade_dev(&wrong, &c2, None, "p1").unwrap_err(), 401);
}
