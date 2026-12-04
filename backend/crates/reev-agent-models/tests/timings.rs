//! ttfb / connect timing capture.
use reev_agent_models::auth::StaticKey;
use reev_agent_models::client::HttpModelClient;
use reev_agent_models::rules::ModelRules;
use reev_agent_models::transport::UreqTransport;
use reev_agent_models::types::*;
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;

fn serve_slow(first_byte_delay: Duration, fail_first: bool) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        let mut n = 0;
        for s in l.incoming() {
            let mut c = s.unwrap();
            let mut buf = vec![0u8; 65536];
            let mut got = 0;
            loop {
                let k = c.read(&mut buf[got..]).unwrap_or(0);
                if k == 0 { break; }
                got += k;
                if let Some(p) = buf[..got].windows(4).position(|w| w == b"\r\n\r\n") {
                    let h = String::from_utf8_lossy(&buf[..p]).to_lowercase();
                    let cl: usize = h.lines().find_map(|l| l.strip_prefix("content-length: ")).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
                    if got >= p + 4 + cl { break; }
                }
            }
            n += 1;
            std::thread::sleep(first_byte_delay);
            if fail_first && n == 1 { let _ = c.write_all(b"HTTP/1.1 529 X\r\nConnection: close\r\n\r\n{}"); continue; }
            let body: String = [
                ("message_start", json!({"type":"message_start","message":{"usage":{"input_tokens":1,"output_tokens":1}}})),
                ("content_block_start", json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}})),
                ("content_block_delta", json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"hi"}})),
                ("content_block_stop", json!({"type":"content_block_stop","index":0})),
                ("message_delta", json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":2}})),
                ("message_stop", json!({"type":"message_stop"})),
            ].iter().map(|(e, d)| format!("event: {e}\ndata: {d}\n\n")).collect();
            let _ = c.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n{body}").as_bytes());
        }
    });
    url
}
fn client(url: &str) -> HttpModelClient {
    let ep = ModelEndpoint { api_type: ApiType::AnthropicMessages, base_url: url.into(), model_id: "GLM-5.3".into(), headers: vec![] };
    HttpModelClient::new(ep, Arc::new(StaticKey("k".into())), Arc::new(UreqTransport::new()), &ModelRules::builtin()).unwrap()
}
fn req() -> TurnRequest { let mut r = TurnRequest::new("s", vec![json!({"role":"user","content":"hi"})]); r.reasoning_level = "high".into(); r }

#[test]
fn ttfb_covers_server_think_time_and_connect_ms_is_passed_through() {
    let url = serve_slow(Duration::from_millis(250), false);
    let c = client(&url).with_connect_ms(37);
    assert_eq!(c.last_timings().ttfb_ms, 0, "nothing measured yet");
    c.stream_turn(&req(), &CancelToken::new(), &mut |_| {}).unwrap();
    let t = c.last_timings();
    assert!(t.ttfb_ms >= 240 && t.ttfb_ms < 2000, "{t:?}");
    assert!(t.total_ms >= t.ttfb_ms);
    assert_eq!((t.connect_ms, t.attempts), (37, 1));
}

#[test]
fn after_a_retry_ttfb_is_the_winning_attempt_and_total_includes_the_wait() {
    struct Nap;
    impl reev_agent_models::retry::Sleeper for Nap { fn sleep(&self, d: Duration, _: &CancelToken) -> bool { std::thread::sleep(d); true } }
    let url = serve_slow(Duration::from_millis(60), true);
    let c = client(&url).with_sleeper(Arc::new(Nap)).with_retry(reev_agent_models::retry::RetryPolicy { base: Duration::from_millis(200), jitter: 0.0, overload_factor: 1.0, ..Default::default() });
    c.stream_turn(&req(), &CancelToken::new(), &mut |_| {}).unwrap();
    let t = c.last_timings();
    assert_eq!(t.attempts, 2);
    assert!(t.total_ms >= 60 + 200 + 60 - 20, "{t:?}");
    assert!(t.ttfb_ms < t.total_ms, "{t:?}");
}

#[test]
fn core_client_probes_connect_once_per_host_when_enabled() {
    use reev_agent_core::traits::{ModelClient, ModelRequest};
    use reev_agent_core::types::Message;
    use reev_agent_models::core_adapter::CoreModelClient;
    use reev_agent_models::directory::ProviderDirectory;
    let url = serve_slow(Duration::from_millis(5), false);
    let rule = json!({"providerId":"local","providerName":"Local","config":{"access":{"type":"api-key","apiKey":"k"},"api":{"type":"anthropic-messages","baseUrl":url},"builtinModelIds":["GLM-5.3"]}});
    let dir = Arc::new(ProviderDirectory::fixed(vec![rule], None));
    let cm = CoreModelClient::new(dir, None, Arc::new(UreqTransport::new()));
    let r = ModelRequest { session_id: None, model: None, model_selection: Some(json!({"providerId":"local","modelId":"GLM-5.3"})), thought_level: Some("high".into()), system: None, messages: vec![Message::user("hi", None)].into(), tools: vec![] };
    let cancel: reev_agent_core::types::Cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
    cm.stream(&r, &cancel, &mut |_| {}).unwrap();
    assert_eq!(cm.last_timings().connect_ms, 0, "probe is opt-in");
    cm.set_connect_probe(true);
    cm.stream(&r, &cancel, &mut |_| {}).unwrap();
    let first = cm.last_timings();
    assert!(first.connect_ms >= 1 && first.ttfb_ms >= 1, "{first:?}");
    cm.stream(&r, &cancel, &mut |_| {}).unwrap();
    assert_eq!(cm.last_timings().connect_ms, 0, "warm after the first request to the host");
}
