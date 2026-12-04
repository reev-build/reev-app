use reev_agent_core::traits::{ModelClient, ModelRequest};
use reev_agent_core::types::{Message};
use reev_agent_models::capabilities::*;
use reev_agent_models::core_adapter::CoreModelClient;
use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::media::*;
use reev_agent_models::rules::ModelRules;
use reev_agent_models::transport::UreqTransport;
use reev_agent_models::ApiType;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

struct Resp { status: u16, headers: Vec<(&'static str, &'static str)>, body: String, piece: usize }
fn ok(body: String) -> Resp { Resp { status: 200, headers: vec![("Content-Type", "text/event-stream")], body, piece: 7 } }
fn err(status: u16, body: &str, headers: Vec<(&'static str, &'static str)>) -> Resp { Resp { status, headers, body: body.into(), piece: 1000 } }

/// Scripted local server: one response per accepted connection; records (headers, body) of each request.
#[allow(clippy::type_complexity)] // request log sink
fn serve(resps: Vec<Resp>) -> (String, Arc<Mutex<Vec<(String, Value)>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(vec![]));
    let s2 = seen.clone();
    std::thread::spawn(move || {
        for r in resps {
            let (mut c, _) = l.accept().unwrap();
            let mut buf = vec![];
            let mut tmp = [0u8; 4096];
            let (head_end, clen) = loop {
                let n = c.read(&mut tmp).unwrap();
                buf.extend_from_slice(&tmp[..n]);
                if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    let h = String::from_utf8_lossy(&buf[..p]).to_lowercase();
                    let cl = h.lines().find_map(|l| l.strip_prefix("content-length: ")).and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(0);
                    break (p + 4, cl);
                }
            };
            while buf.len() < head_end + clen { let n = c.read(&mut tmp).unwrap(); buf.extend_from_slice(&tmp[..n]); }
            let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
            let body: Value = serde_json::from_slice(&buf[head_end..head_end + clen]).unwrap_or(Value::Null);
            s2.lock().unwrap().push((head, body));
            let mut out = format!("HTTP/1.1 {} X\r\nConnection: close\r\n", r.status);
            for (k, v) in &r.headers { out += &format!("{k}: {v}\r\n"); }
            out += "\r\n";
            c.write_all(out.as_bytes()).unwrap();
            for ch in r.body.as_bytes().chunks(r.piece) { c.write_all(ch).unwrap(); c.flush().unwrap(); }
        }
    });
    (url, seen)
}

fn sse(events: &[(&str, Value)]) -> String {
    events.iter().map(|(e, d)| if e.is_empty() { format!("data: {d}\n\n") } else { format!("event: {e}\ndata: {d}\n\n") }).collect()
}

fn anthropic_ok() -> String {
    sse(&[
        ("message_start", json!({"type":"message_start","message":{"usage":{"input_tokens":5,"output_tokens":1}}})),
        ("content_block_start", json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"ok"}})),
        ("content_block_stop", json!({"type":"content_block_stop","index":0})),
        ("message_delta", json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":2}})),
        ("message_stop", json!({"type":"message_stop"})),
    ])
}
fn chat_ok() -> String {
    sse(&[("", json!({"choices":[{"delta":{"content":"ok"},"finish_reason":null}]})), ("", json!({"choices":[{"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":5,"completion_tokens":2}})), ("", json!("[DONE]"))]).replace("data: \"[DONE]\"", "data: [DONE]")
}
fn dir(url: &str, api: &str, key: &str) -> Arc<ProviderDirectory> {
    let rule = json!({"providerId":"local","providerName":"Local","config":{"access":{"type":"api-key","apiKey":key},"api":{"type":api,"baseUrl":url},"personalModelIds":["acme-x","GLM-5.3"]}});
    Arc::new(ProviderDirectory::fixed(vec![rule], None))
}
fn req(model: &str, text: &str, extra: Value) -> ModelRequest {
    // reasoning level is required by models that declare levels (reference parity): GLM-5.3 allows low/high/max,
    // unknown models fall under the catch-all's disabled/enabled.
    let level = if model.starts_with("GLM") { "high" } else { "enabled" };
    let mut sel = json!({"providerId":"local","modelId":model,"options":{"reasoningLevel":level}});
    if let Some(o) = extra.as_object() { for (k, v) in o { sel[k] = v.clone(); } }
    ModelRequest { session_id: None, model: None, model_selection: Some(sel), thought_level: None, system: None, messages: vec![Message::user(text, None)].into(), tools: vec![] }
}
fn cancel() -> reev_agent_core::types::Cancel { Arc::new(AtomicBool::new(false)) }
fn run(c: &CoreModelClient, r: &ModelRequest) -> Result<(), String> { c.stream(r, &cancel(), &mut |_| {}).map(|_| ()).map_err(|e| e.message) }

// ---------------- capability table ----------------
#[test]
fn known_models_come_from_the_table_and_unknown_ones_get_safe_defaults() {
    let rules = ModelRules::builtin();
    let g = lookup(&rules, "GLM-5.3", ApiType::AnthropicMessages, "https://api.z.ai/api/anthropic").unwrap();
    assert_eq!(g.source, "builtin");
    assert!(g.context_window >= 100_000 && g.supports_tools && g.supports_vision);
    assert_eq!(g.supports_cache, Some(true));
    assert!(g.supports_reasoning);
    let u = lookup(&rules, "acme/never-heard-of-it", ApiType::OpenAiChat, "https://gateway.example/v1").unwrap();
    assert_eq!((u.context_window, u.max_output_tokens, u.source), (128_000, 8_192, "default"));
    assert!(u.supports_tools && !u.supports_vision && !u.supports_reasoning, "{u:?}");
    assert_eq!(u.supports_cache, None, "an unknown gateway makes no cache promise");
    assert_eq!(u.to_json()["known"], false);
    // first-party hosts: cache is automatic
    assert_eq!(cache_support(ApiType::OpenAiChat, "https://api.openai.com/v1"), Some(true));
    assert_eq!(cache_support(ApiType::OpenAiChat, "https://api.deepseek.com"), Some(true));
    assert_eq!(cache_support(ApiType::AnthropicMessages, "https://gateway.example"), Some(true));
}

#[test]
fn override_validation_rejects_nonsense_and_names_the_field() {
    for (o, frag) in [
        (json!({}), "modelId"),
        (json!({"modelId":"m"}), "nothing to override"),
        (json!({"modelId":"m","contextWindow":10}), "contextWindow"),
        (json!({"modelId":"m","contextWindow":99_000_000}), "contextWindow"),
        (json!({"modelId":"m","contextWindow":"big"}), "contextWindow"),
        (json!({"modelId":"m","contextWindow":8000,"maxOutputTokens":9000}), "maxOutputTokens"),
        (json!({"modelId":"m","maxOutputTokens":0}), "maxOutputTokens"),
        (json!({"modelId":"m","supportsVision":"yes"}), "supportsVision"),
        (json!({"modelId":"m","contextWindow":8000,"apiType":"carrier-pigeon"}), "apiType"),
    ] {
        let e = override_to_rule(&o).unwrap_err().to_string();
        assert!(e.contains(frag), "{o}: {e}");
    }
    assert!(override_to_rule(&json!({"modelId":"m","supportsTools":false})).is_ok());
}

#[test]
fn overrides_win_persist_and_clear_and_regex_characters_are_literal() {
    let d = dir("http://127.0.0.1:9", "openai-chat-completions", "k");
    let tmp = std::env::temp_dir().join(format!("cap-{}-{}.json", std::process::id(), line!()));
    let _ = std::fs::remove_file(&tmp);
    let store = CapabilityOverrides::new(d.clone(), Some(tmp.clone()));
    assert_eq!(store.get("local", "acme-x").unwrap().source, "default");
    let gen0 = d.generation();
    store.set(&json!({"modelId":"acme-x","contextWindow":32_000,"maxOutputTokens":4_000,"supportsVision":true,"supportsTools":false})).unwrap();
    assert!(d.generation() > gen0, "overrides are live");
    let c = store.get("local", "acme-x").unwrap();
    assert_eq!((c.context_window, c.max_output_tokens, c.supports_vision, c.supports_tools, c.source), (32_000, 4_000, true, false, "override"));
    // the catalog the UI sees uses the override too
    let cat = d.catalog(&d.rules());
    let e = cat.iter().find(|e| e["ref"]["modelId"] == "acme-x").unwrap();
    assert_eq!((e["contextWindow"].as_u64(), e["supportsImage"].as_bool()), (Some(32_000), Some(true)));
    // dots and slashes in model ids are literal, not regex
    store.set(&json!({"modelId":"vendor/m.1","contextWindow":50_000})).unwrap();
    let rules = d.rules();
    assert_eq!(lookup(&rules, "vendor/m.1", ApiType::OpenAiChat, "http://x").unwrap().context_window, 50_000);
    assert_eq!(lookup(&rules, "vendor/mx1", ApiType::OpenAiChat, "http://x").unwrap().context_window, 128_000);
    // set replaces by key; file is private and survives a restart
    store.set(&json!({"modelId":"ACME-X","contextWindow":64_000})).unwrap();
    assert_eq!(store.list().len(), 2);
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; assert_eq!(std::fs::metadata(&tmp).unwrap().permissions().mode() & 0o777, 0o600); }
    let d2 = dir("http://127.0.0.1:9", "openai-chat-completions", "k");
    let again = CapabilityOverrides::new(d2, Some(tmp.clone()));
    assert_eq!(again.get("local", "acme-x").unwrap().context_window, 64_000);
    assert!(again.clear("acme-x", None, None).unwrap());
    assert!(!again.clear("acme-x", None, None).unwrap());
    assert_eq!(again.get("local", "acme-x").unwrap().source, "default");
    // a corrupt entry in the file is dropped, not fatal
    std::fs::write(&tmp, r#"[{"modelId":"ok-m","contextWindow":20000},{"modelId":"bad","contextWindow":1},"junk"]"#).unwrap();
    let third = CapabilityOverrides::new(dir("http://127.0.0.1:9", "openai-chat-completions", "k"), Some(tmp.clone()));
    assert_eq!(third.list().len(), 1);
    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn rpc_surface() {
    let store = CapabilityOverrides::new(dir("http://127.0.0.1:9", "openai-chat-completions", "k"), None);
    assert!(store.call("capabilities.get", &json!({"providerId":"local"})).is_err());
    assert_eq!(store.call("capabilities.get", &json!({"providerId":"local","modelId":"acme-x"})).unwrap()["source"], "default");
    assert!(store.call("capabilities.get", &json!({"providerId":"nope","modelId":"x"})).is_err());
    store.call("capabilities.set", &json!({"modelId":"acme-x","contextWindow":16_000})).unwrap();
    let l = store.call("capabilities.list", &json!({})).unwrap();
    assert_eq!((l["overrides"].as_array().unwrap().len(), l["defaults"]["contextWindow"].as_u64()), (1, Some(128_000)));
    assert!(store.call("capabilities.set", &json!({"modelId":"acme-x","contextWindow":5})).is_err());
    assert_eq!(store.call("capabilities.clear", &json!({"modelId":"acme-x"})).unwrap()["removed"], true);
    assert!(store.call("capabilities.nope", &json!({})).is_err());
}

#[test]
fn the_output_clamp_uses_safe_defaults_then_overrides() {
    let (url, seen) = serve(vec![ok(anthropic_ok()), ok(anthropic_ok()), ok(anthropic_ok())]);
    let d = dir(&url, "anthropic-messages", "k");
    let c = CoreModelClient::new(d.clone(), None, Arc::new(UreqTransport::new()));
    run(&c, &req("acme-x", "hi", json!({}))).unwrap();
    run(&c, &req("GLM-5.3", "hi", json!({}))).unwrap();
    let store = CapabilityOverrides::new(d, None);
    store.set(&json!({"modelId":"acme-x","maxOutputTokens":2_000})).unwrap();
    run(&c, &req("acme-x", "hi", json!({}))).unwrap();
    let s = seen.lock().unwrap();
    assert_eq!(s[0].1["max_tokens"], 8_192, "unknown model: safe output cap");
    assert!(s[1].1["max_tokens"].as_u64().unwrap() > 8_192, "a known model keeps its table value");
    assert_eq!(s[2].1["max_tokens"], 2_000, "user override wins");
}

// ---------------- requestAuth ----------------
fn head_has(h: &str, needle: &str) -> bool { h.to_lowercase().contains(&needle.to_lowercase()) }

#[test]
fn request_auth_replaces_the_stored_key_for_one_request_only() {
    let (url, seen) = serve(vec![ok(anthropic_ok()), ok(anthropic_ok())]);
    let c = CoreModelClient::new(dir(&url, "anthropic-messages", "stored-key-111111"), None, Arc::new(UreqTransport::new()));
    run(&c, &req("GLM-5.3", "hi", json!({"requestAuth":{"apiKey":"per-request-key-222222","headers":{"X-Zcode":"hdr-value-333333"}}}))).unwrap();
    run(&c, &req("GLM-5.3", "hi", json!({}))).unwrap();
    let s = seen.lock().unwrap();
    assert!(head_has(&s[0].0, "x-api-key: per-request-key-222222") && head_has(&s[0].0, "x-zcode: hdr-value-333333"), "{}", s[0].0);
    assert!(!head_has(&s[0].0, "stored-key-111111"), "the stored key is not sent when requestAuth has one");
    assert!(head_has(&s[1].0, "x-api-key: stored-key-111111") && !head_has(&s[1].0, "per-request") && !head_has(&s[1].0, "x-zcode"), "the next request is back to stored auth: {}", s[1].0);
    for (_, b) in s.iter() { assert!(!b.to_string().contains("requestAuth") && !b.to_string().contains("per-request-key"), "never in the body"); }
}

#[test]
fn request_auth_headers_only_keeps_the_stored_key_and_openai_style_works() {
    let (url, seen) = serve(vec![ok(chat_ok())]);
    let c = CoreModelClient::new(dir(&url, "openai-chat-completions", "stored-key-111111"), None, Arc::new(UreqTransport::new()));
    run(&c, &req("acme-x", "hi", json!({"requestAuth":{"apiKeyId":"k1","accountScope":"ab".repeat(32),"headers":{"authorization":"Bearer other-token-444444"}}}))).unwrap();
    let h = &seen.lock().unwrap()[0].0;
    assert!(head_has(h, "authorization: Bearer other-token-444444") && !head_has(h, "stored-key-111111"), "{h}");
    assert!(!head_has(h, "accountScope") && !head_has(h, "apiKeyId"), "ids are not headers");
}

#[test]
fn bad_request_auth_is_a_config_error_and_secrets_are_redacted_from_provider_errors() {
    let c = CoreModelClient::new(dir("http://127.0.0.1:9", "anthropic-messages", "k"), None, Arc::new(UreqTransport::new()));
    for ra in [json!({"apiKey":""}), json!({"apiKey":5}), json!({"headers":{"a b":"x"}}), json!({"headers":{"x":"a\nb"}}), json!({"headers":{"x":1}}), json!({"headers":[1]})] {
        let e = c.stream(&req("GLM-5.3", "hi", json!({"requestAuth":ra})), &cancel(), &mut |_| {}).unwrap_err();
        assert_eq!(e.kind, "config", "{ra}: {e:?}");
    }
    // a provider that echoes the key back in its 401 body
    let (url, _) = serve(vec![err(401, r#"{"error":{"message":"invalid key per-request-key-222222 for user"}}"#, vec![])]);
    let c = CoreModelClient::new(dir(&url, "anthropic-messages", "k"), None, Arc::new(UreqTransport::new()));
    let e = c.stream(&req("GLM-5.3", "hi", json!({"requestAuth":{"apiKey":"per-request-key-222222"}})), &cancel(), &mut |_| {}).unwrap_err();
    assert_eq!(e.kind, "auth");
    assert!(!e.message.contains("per-request-key-222222") && e.message.contains("***"), "{}", e.message);
}

// ---------------- media ----------------
#[test]
fn marker_parsing() {
    let m = parse_marker("[Attachment (image): photo.png ref=artifact://abc/1]").unwrap();
    assert_eq!((m.kind, m.name.as_str(), m.reference.as_deref()), (Kind::Image, "photo.png", Some("artifact://abc/1")));
    let m = parse_marker("[Attachment (pdf): /data/user/0/app/files/report.pdf]").unwrap();
    assert_eq!((m.kind, m.reference.as_deref()), (Kind::Pdf, Some("/data/user/0/app/files/report.pdf")));
    let m = parse_marker("[Attachment (video): my clip final.mp4 ref=data:video/mp4;base64,AAAA]").unwrap();
    assert_eq!((m.name.as_str(), m.reference.as_deref()), ("my clip final.mp4", Some("data:video/mp4;base64,AAAA")));
    let m = parse_marker("[Attachment (image): scan.png]").unwrap();
    assert_eq!(m.reference, None, "a bare name has nowhere to read from");
    for no in ["[Attachment: notes.txt]\nhello", "[Attachment (audio): a.mp3 ref=x]", "see [Attachment (image): a.png ref=x] here", "[Attachment (image): ]", "plain text"] {
        assert!(parse_marker(no).is_none(), "{no}");
    }
    // Arabic file names
    let m = parse_marker("[Attachment (pdf): فاتورة.pdf ref=artifact://x/2]").unwrap();
    assert_eq!(m.name, "فاتورة.pdf");
}

const PNG: [u8; 12] = [0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0, 0, 0];
fn data_url(mime: &str, bytes: &[u8]) -> String {
    use base64::Engine;
    format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}
fn wire(text: &str) -> Vec<Value> { vec![json!({"role":"user","content":[{"type":"text","text":text}]})] }
const ALL: MediaCaps = MediaCaps { image: true, pdf: true, video: false };

#[test]
fn local_resolver_reads_data_urls_and_paths_and_enforces_size() {
    let r = LocalResolver::default();
    let m = r.resolve(&data_url("image/png", &PNG), 1000).unwrap();
    assert_eq!((m.bytes.as_slice(), m.mime.as_str()), (&PNG[..], "image/png"));
    let m = r.resolve("data:text/plain,hello%20world", 100).unwrap();
    assert_eq!(m.bytes, b"hello world");
    assert!(r.resolve(&data_url("image/png", &vec![1u8; 5000]), 1000).unwrap_err().contains("larger"));
    assert!(r.resolve("data:oops", 10).is_err());
    let p = std::env::temp_dir().join(format!("m-{}.bin", std::process::id()));
    std::fs::write(&p, PNG).unwrap();
    let m = r.resolve(p.to_str().unwrap(), 100).unwrap();
    assert_eq!(m.mime, "image/png", "type comes from the bytes, not the extension");
    assert!(r.resolve(p.to_str().unwrap(), 4).unwrap_err().contains("larger"));
    assert!(r.resolve("/definitely/not/here.png", 100).is_err());
    assert!(r.resolve("/tmp", 100).is_err());
    assert!(r.resolve("artifact://x/1", 100).unwrap_err().contains("no resolver"));
    struct Host;
    impl MediaResolver for Host { fn resolve(&self, r: &str, _: usize) -> Result<Media, String> { if r == "artifact://x/1" { Ok(Media { bytes: PNG.to_vec(), mime: "image/png".into() }) } else { Err("unknown artifact".into()) } } }
    let r = LocalResolver { inner: Some(Arc::new(Host)) };
    assert!(r.resolve("artifact://x/1", 100).is_ok());
    assert_eq!(r.resolve("artifact://x/2", 100).unwrap_err(), "unknown artifact");
    let _ = std::fs::remove_file(p);
}

#[test]
fn resolution_makes_blocks_or_short_notes() {
    let r = LocalResolver::default();
    let mut w = wire(&format!("[Attachment (image): a.png ref={}]", data_url("image/png", &PNG)));
    assert_eq!(resolve_attachments(&mut w, ApiType::AnthropicMessages, ALL, &r), 1);
    assert_eq!((w[0]["content"][0]["type"].as_str(), w[0]["content"][0]["source"]["media_type"].as_str()), (Some("image"), Some("image/png")));
    // pdf on a first-party API: document block
    let mut w = wire(&format!("[Attachment (pdf): a.pdf ref={}]", data_url("application/pdf", b"%PDF-1.7 x")));
    assert_eq!(resolve_attachments(&mut w, ApiType::AnthropicMessages, ALL, &r), 1);
    assert_eq!(w[0]["content"][0]["type"], "document");
    // refusals are notes, never errors
    for (text, caps, frag) in [
        (format!("[Attachment (image): a.png ref={}]", data_url("image/png", &PNG)), MediaCaps { image: false, ..ALL }, "cannot read images"),
        (format!("[Attachment (pdf): a.pdf ref={}]", data_url("application/pdf", b"%PDF-1")), MediaCaps { pdf: false, ..ALL }, "PDFs"),
        ("[Attachment (video): v.mp4 ref=data:video/mp4;base64,AAAAAAAAAAAAAAAA]".to_string(), ALL, "video"),
        ("[Attachment (image): scan.png]".to_string(), ALL, "no readable location"),
        ("[Attachment (image): gone.png ref=/no/such/file.png]".to_string(), ALL, "cannot read"),
        (format!("[Attachment (image): fake.png ref={}]", data_url("image/png", b"not an image at all")), ALL, "unsupported file type"),
        (format!("[Attachment (pdf): fake.pdf ref={}]", data_url("image/png", &PNG)), ALL, "unsupported file type"),
    ] {
        let mut w = wire(&text);
        assert_eq!(resolve_attachments(&mut w, ApiType::AnthropicMessages, caps, &r), 0, "{text}");
        let t = w[0]["content"][0]["text"].as_str().unwrap();
        assert!(t.contains("was not sent to the model") && t.contains(frag), "{t}");
    }
    // only user text blocks that are exactly a marker change; assistant text and tool results stay
    let mut w = vec![json!({"role":"assistant","content":[{"type":"text","text":"[Attachment (image): a.png ref=data:image/png;base64,AAAA]"}]}),
        json!({"role":"user","content":[{"type":"tool_result","tool_use_id":"t","content":"[Attachment (image): a.png ref=x]"},{"type":"text","text":"look at [Attachment (image): a.png ref=x] please"}]})];
    let before = w.clone();
    resolve_attachments(&mut w, ApiType::AnthropicMessages, ALL, &r);
    assert_eq!(w, before);
    // deterministic: same input, same blocks (cache-stable)
    let t = format!("[Attachment (image): a.png ref={}]", data_url("image/png", &PNG));
    let (mut a, mut b) = (wire(&t), wire(&t));
    resolve_attachments(&mut a, ApiType::OpenAiChat, ALL, &r); resolve_attachments(&mut b, ApiType::OpenAiChat, ALL, &r);
    assert_eq!(a, b);
}

#[test]
fn caps_follow_the_model_and_host() {
    assert!(caps_for(ApiType::AnthropicMessages, "https://api.anthropic.com", false).pdf);
    assert!(!caps_for(ApiType::AnthropicMessages, "https://api.z.ai/api/anthropic", true).pdf);
    assert!(caps_for(ApiType::OpenAiChat, "https://api.openai.com/v1", true).image);
    assert!(!caps_for(ApiType::OpenAiChat, "https://api.openai.com/v1", false).image);
}

#[test]
fn images_reach_the_wire_for_vision_models_and_become_notes_otherwise() {
    let ref_ = data_url("image/png", &PNG);
    let text = format!("[Attachment (image): a.png ref={ref_}]");
    // Anthropic wire with a vision override
    let (url, seen) = serve(vec![ok(anthropic_ok()), ok(anthropic_ok())]);
    let d = dir(&url, "anthropic-messages", "k");
    let c = CoreModelClient::new(d.clone(), None, Arc::new(UreqTransport::new()));
    run(&c, &req("acme-x", &text, json!({}))).unwrap();
    CapabilityOverrides::new(d, None).set(&json!({"modelId":"acme-x","supportsVision":true})).unwrap();
    run(&c, &req("acme-x", &text, json!({}))).unwrap();
    let s = seen.lock().unwrap();
    let first = s[0].1["messages"].to_string();
    assert!(first.contains("cannot read images") && !first.contains("base64"), "{first}");
    let c0 = &s[1].1["messages"][0]["content"][0];
    assert_eq!((c0["type"].as_str(), c0["source"]["type"].as_str(), c0["source"]["media_type"].as_str()), (Some("image"), Some("base64"), Some("image/png")));
    drop(s);
    // OpenAI chat wire
    let (url, seen) = serve(vec![ok(chat_ok())]);
    let d = dir(&url, "openai-chat-completions", "k");
    CapabilityOverrides::new(d.clone(), None).set(&json!({"modelId":"acme-x","supportsVision":true})).unwrap();
    let c = CoreModelClient::new(d, None, Arc::new(UreqTransport::new()));
    run(&c, &req("acme-x", &text, json!({}))).unwrap();
    let u = &seen.lock().unwrap()[0].1["messages"];
    assert!(u.to_string().contains("data:image/png;base64,"), "{u}");
}

#[test]
fn the_host_resolver_serves_artifact_refs() {
    struct Host;
    impl MediaResolver for Host { fn resolve(&self, r: &str, _: usize) -> Result<Media, String> { if r.starts_with("artifact://") { Ok(Media { bytes: PNG.to_vec(), mime: "image/png".into() }) } else { Err("no".into()) } } }
    let (url, seen) = serve(vec![ok(anthropic_ok())]);
    let d = dir(&url, "anthropic-messages", "k");
    CapabilityOverrides::new(d.clone(), None).set(&json!({"modelId":"acme-x","supportsVision":true})).unwrap();
    let c = CoreModelClient::new(d, None, Arc::new(UreqTransport::new()));
    c.set_media_resolver(Some(Arc::new(Host)));
    run(&c, &req("acme-x", "[Attachment (image): shot.png ref=artifact://s/9]", json!({}))).unwrap();
    assert_eq!(seen.lock().unwrap()[0].1["messages"][0]["content"][0]["type"], "image");
}
