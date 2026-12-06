//! A read that outlives the transport's own read timeout is a stall, and the client is the only place that
//! can see it: it holds the clock and, through the getter, the timeout that request was running under. These
//! tests pin the discriminator (a timeout is not any IO error), the threshold (no stated timeout, no report),
//! and that the failure still comes back as a failure.

use reev_agent_core::traits::{ModelClient, ModelEvent, ModelRequest};
use reev_agent_core::types::{Cancel, Message};
use reev_agent_models::core_adapter::CoreModelClient;
use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::retry::RetryPolicy;
use reev_agent_models::transport::{HttpRequest, HttpTransport, TransportError};
use serde_json::json;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

fn dir() -> Arc<ProviderDirectory> {
    let rule = json!({"providerId":"local","providerName":"Local","config":{"access":{"type":"api-key","apiKey":"k-111111"},"api":{"type":"anthropic-messages","baseUrl":"https://api.example.com/v1"},"personalModelIds":["acme-x"]}});
    Arc::new(ProviderDirectory::fixed(vec![rule], None))
}
fn req() -> ModelRequest {
    ModelRequest { session_id: None, model: None, model_selection: Some(json!({"providerId":"local","modelId":"acme-x","options":{"reasoningLevel":"enabled"}})), thought_level: None, system: None, messages: vec![Message::user("hi", None)].into(), tools: vec![] }
}
fn cancel() -> Cancel { Arc::new(AtomicBool::new(false)) }

/// States a read timeout (or refuses to) and then fails the read after `sleep_ms` of silence.
struct Slow { timeout_ms: Option<u64>, sleep_ms: u64 }
impl HttpTransport for Slow {
    fn read_timeout_ms(&self, _url: &str) -> Option<u64> { self.timeout_ms }
    fn post_stream(&self, _r: &HttpRequest, _on: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), TransportError> {
        std::thread::sleep(Duration::from_millis(self.sleep_ms));
        Err(TransportError::Io("read timed out".into()))
    }
}

/// One attempt only: the stall is what is under test, not the retry budget.
fn client(t: Slow) -> CoreModelClient {
    let mut c = CoreModelClient::new(dir(), None, Arc::new(t));
    c.retry = RetryPolicy { max_attempts: 1, base: Duration::ZERO, cap: Duration::ZERO, factor: 1.0, jitter: 0.0, max_total_delay: Duration::ZERO };
    c
}

fn events(c: &CoreModelClient) -> (Vec<ModelEvent>, bool) {
    let mut seen = vec![];
    let r = c.stream(&req(), &cancel(), &mut |e| seen.push(e));
    (seen, r.is_err())
}

#[test]
fn a_silence_at_the_stated_timeout_is_a_stall_and_the_failure_still_comes_back() {
    let c = client(Slow { timeout_ms: Some(20), sleep_ms: 60 });
    let (seen, failed) = events(&c);
    let stalls: Vec<(u64, u64)> = seen.iter().filter_map(|e| match e {
        ModelEvent::Stalled { idle_ms, timeout_ms } => Some((*idle_ms, *timeout_ms)),
        _ => None,
    }).collect();
    assert_eq!(stalls.len(), 1, "one read, one stall: {seen:?}");
    let (idle_ms, timeout_ms) = stalls[0];
    assert_eq!(timeout_ms, 20, "the timeout the transport stated, not a configured default");
    assert!(idle_ms >= 20, "the idle is measured from the last byte and must reach the threshold, got {idle_ms}");
    assert!(failed, "reporting a stall must not swallow the failure");
}

#[test]
fn a_failure_that_is_not_a_timeout_reports_no_stall() {
    let c = client(Slow { timeout_ms: Some(5_000), sleep_ms: 0 });
    let (seen, failed) = events(&c);
    assert!(failed, "the error path is unchanged");
    assert!(!seen.iter().any(|e| matches!(e, ModelEvent::Stalled { .. })), "an immediate IO error is not a stall: {seen:?}");
}

#[test]
fn a_transport_that_states_no_timeout_reports_no_stall() {
    let c = client(Slow { timeout_ms: None, sleep_ms: 60 });
    let (seen, failed) = events(&c);
    assert!(failed, "the error path is unchanged");
    assert!(!seen.iter().any(|e| matches!(e, ModelEvent::Stalled { .. })), "no threshold to compare the silence to, so no finding: {seen:?}");
}
