//! The effective stream timeout is a chain, not a setting: transport advice -> CoreModelClient -> each
//! wrapper -> whoever reports it. Every hop is proved here separately, and a transport that cannot state a
//! value must arrive at the top as absent, never as a configured default or a zero.

use reev_agent_core::traits::{ModelClient, ModelRequest};
use reev_agent_core::types::{Cancel, Message};
use reev_agent_models::adaptive::{host_of, AdaptiveTransport, TimeoutAdvisor};
use reev_agent_models::core_adapter::CoreModelClient;
use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::overrides::OverrideClient;
use reev_agent_models::telemetry::MeteredClient;
use reev_agent_models::transport::{HttpRequest, HttpTransport, TransportError};
use serde_json::json;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

fn dir(url: &str) -> Arc<ProviderDirectory> {
    let rule = json!({"providerId":"local","providerName":"Local","config":{"access":{"type":"api-key","apiKey":"k-111111"},"api":{"type":"anthropic-messages","baseUrl":url},"personalModelIds":["acme-x"]}});
    Arc::new(ProviderDirectory::fixed(vec![rule], None))
}
fn req() -> ModelRequest {
    ModelRequest { session_id: None, model: None, model_selection: Some(json!({"providerId":"local","modelId":"acme-x","options":{"reasoningLevel":"enabled"}})), thought_level: None, system: None, messages: vec![Message::user("hi", None)].into(), tools: vec![] }
}
fn cancel() -> Cancel { Arc::new(AtomicBool::new(false)) }

/// A transport that states a fixed read timeout (or refuses to state one) and fails every request. The
/// recording happens when the endpoint resolves, before any byte moves, which is exactly where the number
/// has to come from: the transport, for this URL.
struct Told(Option<u64>);
impl HttpTransport for Told {
    fn read_timeout_ms(&self, _url: &str) -> Option<u64> { self.0 }
    fn post_stream(&self, _r: &HttpRequest, _on: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), TransportError> { Err(TransportError::Status { status: 400, retry_after: None, body: "no network in this test".into() }) }
}

/// One request through `core`, ignoring its failure: only the recorded timeout is under test.
fn touch(core: &CoreModelClient) { let _ = core.stream(&req(), &cancel(), &mut |_| {}); }

#[test]
fn the_top_reports_the_number_the_transport_states() {
    let core = CoreModelClient::new(dir("https://api.example.com/v1"), None, Arc::new(Told(Some(45_000))));
    assert_eq!(core.stream_timeout_ms(), None, "nothing asked yet: no request has resolved an endpoint");
    touch(&core);
    assert_eq!(core.stream_timeout_ms(), Some(45_000), "the transport's own number, not a default");
}

#[test]
fn a_transport_that_cannot_state_one_is_absent_at_the_top() {
    let core = CoreModelClient::new(dir("https://api.example.com/v1"), None, Arc::new(Told(None)));
    touch(&core);
    assert_eq!(core.stream_timeout_ms(), None, "absent, not zero and not a configured default");
    let top = MeteredClient::new(Arc::new(OverrideClient::new(Arc::new(CoreModelClient::new(dir("https://api.example.com/v1"), None, Arc::new(Told(None)))))));
    assert_eq!(top.stream_timeout_ms(), None, "and it stays absent through every wrapper");
}

#[test]
fn the_chain_crosses_both_hops_and_tracks_the_advice() {
    let adv = Arc::new(TimeoutAdvisor::new());
    let inner = Arc::new(Told(None));
    let transport = Arc::new(AdaptiveTransport::new(adv.clone(), move |_, _| inner.clone()));
    let core = Arc::new(CoreModelClient::new(dir("https://api.example.com/v1"), None, transport));
    // two wrappers on top: the value has to survive each of them, not just the one nearest the client
    let mid = Arc::new(OverrideClient::new(core.clone()));
    let top = MeteredClient::new(mid);
    touch(&core);
    let default_read = 320_000; // 300 s default, bucketed to the next transport size
    assert_eq!(core.stream_timeout_ms(), Some(default_read), "bottom hop: the advisor's default advice");
    assert_eq!(top.stream_timeout_ms(), Some(default_read), "top hop: every wrapper passes it through");
    // the advisor learns this host is fast; the reported number follows the advice, it is not a setting
    let host = host_of("https://api.example.com/v1");
    for _ in 0..8 { adv.observe(&host, 500.0, 200.0); }
    touch(&core);
    assert_eq!(core.stream_timeout_ms(), Some(40_000), "advice moved to a 30 s floor, bucketed to 40 s");
    assert_eq!(top.stream_timeout_ms(), Some(40_000), "and the top sees the new number too");
}
