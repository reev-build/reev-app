use reev_agent_models::adaptive::*;
use reev_agent_models::transport::*;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[test]
fn defaults_until_enough_samples_then_p95_with_floors_and_caps() {
    let a = TimeoutAdvisor::new();
    assert_eq!(a.advise("h:443"), (Duration::from_secs(20), Duration::from_secs(300)));
    for _ in 0..7 { a.observe("h:443", 500.0, 200.0); }
    assert_eq!(a.advise("h:443").1, Duration::from_secs(300), "7 samples are not enough");
    a.observe("h:443", 500.0, 200.0);
    let (c, r) = a.advise("h:443");
    assert_eq!((c, r), (Duration::from_secs(5), Duration::from_secs(30)), "fast provider: floors apply");
    for _ in 0..50 { a.observe("slow:443", 20_000.0, 60_000.0); }
    let (c, r) = a.advise("slow:443");
    assert_eq!(c, Duration::from_secs(20));
    assert_eq!(r, Duration::from_secs(240), "4 x 60 s worst silence");
    for _ in 0..50 { a.observe("huge:443", 1e6, 1e6); }
    assert_eq!(a.advise("huge:443"), (Duration::from_secs(30), Duration::from_secs(600)), "caps apply");
    // an outlier inside the window moves p95 only when it is 5%+ of samples; old data ages out
    for _ in 0..50 { a.observe("slow:443", 500.0, 200.0); }
    assert_eq!(a.advise("slow:443").1, Duration::from_secs(30));
}
#[test]
fn buckets_are_powers_of_two_seconds() {
    assert_eq!(bucket(Duration::from_secs(3)), Duration::from_secs(5));
    assert_eq!(bucket(Duration::from_secs(30)), Duration::from_secs(40));
    assert_eq!(bucket(Duration::from_secs(300)), Duration::from_secs(320));
    assert_eq!(bucket(Duration::from_secs(9999)), Duration::from_secs(640));
    assert_eq!(host_of("https://api.example.com/v1/x"), "api.example.com:443");
}

struct Fake { label: String, log: Arc<Mutex<Vec<String>>>, fail: bool }
impl HttpTransport for Fake {
    fn read_timeout_ms(&self, _url: &str) -> Option<u64> { None }
    fn post_stream(&self, _r: &HttpRequest, on: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), TransportError> {
        self.log.lock().unwrap().push(self.label.clone());
        if self.fail { return Err(TransportError::Io("x".into())); }
        std::thread::sleep(Duration::from_millis(5)); on(b"a"); std::thread::sleep(Duration::from_millis(5)); on(b"b"); Ok(())
    }
}
#[test]
fn transport_follows_the_advice_and_learns_only_from_successes() {
    let log = Arc::new(Mutex::new(vec![]));
    let l2 = log.clone();
    let adv = Arc::new(TimeoutAdvisor::new());
    let t = AdaptiveTransport::new(adv.clone(), move |c, r| Arc::new(Fake { label: format!("{}/{}", c.as_secs(), r.as_secs()), log: l2.clone(), fail: false }));
    let req = HttpRequest { url: "https://p.example/v1", headers: &[], body: b"{}" };
    let mut got = 0;
    t.post_stream(&req, &mut |_| { got += 1; true }).unwrap();
    assert_eq!(got, 2);
    assert_eq!(log.lock().unwrap()[0], "20/320", "defaults, bucketed");
    for _ in 0..10 { t.post_stream(&req, &mut |_| true).unwrap(); }
    assert_eq!(log.lock().unwrap().last().unwrap(), "5/40", "learned: fast host gets short timeouts (30 s floor bucketed to 40)");
    // a failing transport teaches nothing
    let a2 = Arc::new(TimeoutAdvisor::new());
    let t2 = AdaptiveTransport::new(a2.clone(), |_, _| Arc::new(Fake { label: "f".into(), log: Default::default(), fail: true }));
    for _ in 0..20 { assert!(t2.post_stream(&req, &mut |_| true).is_err()); }
    assert_eq!(a2.advise("p.example:443"), (Duration::from_secs(20), Duration::from_secs(300)));
}
