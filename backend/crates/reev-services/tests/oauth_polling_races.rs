//! Ports of the oauthService polling race cases: cancel / newer flow while the init response is in flight.
use reev_services::cipher::Cipher;
use reev_services::credential::CredentialService;
use reev_services::oauth::{OAuthService, PollingConfig};
use reev_services::oauth_providers::{default_adapters, HttpClient, HttpRequest, HttpResponse};
use serde_json::json;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

/// Blocks every request until the test releases it, so the init response is "in flight".
struct Gated { entered: Mutex<Sender<()>>, release: Mutex<Receiver<()>>, state: &'static str }
impl HttpClient for Gated {
    fn send(&self, _r: HttpRequest) -> Result<HttpResponse, String> {
        self.entered.lock().unwrap().send(()).unwrap();
        self.release.lock().unwrap().recv().unwrap();
        let exp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() + 300;
        Ok(HttpResponse { status: 200, body: json!({"code":0,"data":{"flow_id":"f","authorize_url":format!("https://x.example/auth?state={}",self.state),"expires_at":exp,"poll_interval_sec":2}}).to_string() })
    }
}
struct Null;
impl HttpClient for Null { fn send(&self, _r: HttpRequest) -> Result<HttpResponse, String> { Err("unused".into()) } }

fn svc(d: &tempfile::TempDir) -> (Arc<OAuthService>, Sender<()>, Receiver<()>) {
    let creds = Arc::new(CredentialService::new(d.path().join("c"), Cipher::from_secret("k")));
    let svc = OAuthService::new(creds, default_adapters(&HashMap::new(), Arc::new(Null)).unwrap());
    let (etx, erx) = channel();
    let (rtx, rrx) = channel();
    svc.set_polling(PollingConfig { http: Arc::new(Gated { entered: Mutex::new(etx), release: Mutex::new(rrx), state: "ST" }), env: HashMap::new() });
    (Arc::new(svc), rtx, erx)
}

#[test]
fn cancel_during_init_discards_the_response() {
    let d = tempfile::tempdir().unwrap();
    let (s, release, entered) = svc(&d);
    let s2 = s.clone();
    let h = std::thread::spawn(move || s2.start_oauth_with_polling("zai"));
    entered.recv().unwrap();
    s.cancel_pending();
    release.send(()).unwrap();
    let err = h.join().unwrap().unwrap_err();
    assert_eq!(err.to_string(), "OAuth flow 已被新的登录请求替换");
    // nothing pending: polling is a no-op, no session persisted
    assert!(s.poll_pending_oauth().unwrap().is_none());
    assert!(s.get_active_provider().unwrap().is_none());
}

#[test]
fn cancel_of_another_provider_keeps_the_in_flight_init() {
    let d = tempfile::tempdir().unwrap();
    let (s, release, entered) = svc(&d);
    let s2 = s.clone();
    let h = std::thread::spawn(move || s2.start_oauth_with_polling("zai"));
    entered.recv().unwrap();
    s.cancel_pending_for(Some("bigmodel"));
    release.send(()).unwrap();
    let ok = h.join().unwrap().unwrap();
    assert_eq!(ok["provider"], "zai");
    assert_eq!(ok["state"], "ST");
    // a cancel scoped to the matching provider now clears it
    s.cancel_pending_for(Some("zai"));
    assert!(s.poll_pending_oauth().unwrap().is_none());
}

#[test]
fn newer_flow_wins_over_an_older_late_init_response() {
    let d = tempfile::tempdir().unwrap();
    let (s, release, entered) = svc(&d);
    let s1 = s.clone();
    let old = std::thread::spawn(move || s1.start_oauth_with_polling("zai"));
    entered.recv().unwrap();
    let s2 = s.clone();
    let newer = std::thread::spawn(move || s2.start_oauth_with_polling("zai"));
    entered.recv().unwrap();
    release.send(()).unwrap();
    release.send(()).unwrap();
    let (a, b) = (old.join().unwrap(), newer.join().unwrap());
    // exactly one flow survives: the one started last
    assert!(a.is_err() && b.is_ok(), "older={a:?} newer={b:?}");
    assert_eq!(a.unwrap_err().to_string(), "OAuth flow 已被新的登录请求替换");
}
