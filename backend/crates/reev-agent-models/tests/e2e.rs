use reev_agent_core::traits::{ModelClient, ModelEvent, ModelRequest, StopReason as CoreStop};
use reev_agent_core::types::{Message, Part, Role, ToolSpec};
use reev_agent_models::auth::{AuthSource, StaticKey};
use reev_agent_models::client::HttpModelClient;
use reev_agent_models::core_adapter::{to_wire_messages, CoreModelClient};
use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::retry::{RetryPolicy, Sleeper};
use reev_agent_models::rules::ModelRules;
use reev_agent_models::transport::UreqTransport;
use reev_agent_models::*;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Resp { status: u16, headers: Vec<(&'static str, &'static str)>, body: String, piece: usize }
fn ok(body: String) -> Resp { Resp { status: 200, headers: vec![("Content-Type", "text/event-stream")], body, piece: 7 } }
fn err(status: u16, body: &str, headers: Vec<(&'static str, &'static str)>) -> Resp { Resp { status, headers, body: body.into(), piece: 1000 } }

/// Scripted local server: one response per accepted connection; records (headers, body) of each request.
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
fn anthropic_stream() -> String {
    sse(&[
        ("message_start", json!({"type":"message_start","message":{"usage":{"input_tokens":120,"cache_read_input_tokens":80,"output_tokens":1}}})),
        ("content_block_start", json!({"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":""}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"أفكر"}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"sig1"}})),
        ("content_block_stop", json!({"type":"content_block_stop","index":0})),
        ("content_block_start", json!({"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"مرحبا "}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"يا أحمد"}})),
        ("content_block_stop", json!({"type":"content_block_stop","index":1})),
        ("content_block_start", json!({"type":"content_block_start","index":2,"content_block":{"type":"tool_use","id":"tu1","name":"read","input":{}}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"{\"path\":"}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"\"ملف.txt\"}"}})),
        ("content_block_stop", json!({"type":"content_block_stop","index":2})),
        ("message_delta", json!({"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":42}})),
        ("message_stop", json!({"type":"message_stop"})),
    ])
}
fn endpoint(url: &str, api: ApiType, model: &str) -> ModelEndpoint {
    ModelEndpoint { api_type: api, base_url: url.into(), model_id: model.into(), headers: vec![("X-Extra".into(), "1".into())] }
}
fn client(url: &str, api: ApiType, model: &str, auth: Arc<dyn AuthSource>) -> HttpModelClient {
    HttpModelClient::new(endpoint(url, api, model), auth, Arc::new(UreqTransport::new()), &ModelRules::builtin()).unwrap()
}
struct NoSleep(Mutex<Vec<Duration>>);
impl Sleeper for NoSleep { fn sleep(&self, d: Duration, _: &CancelToken) -> bool { self.0.lock().unwrap().push(d); true } }
fn req() -> TurnRequest {
    let mut r = TurnRequest::new("sys", vec![json!({"role":"user","content":"اقرأ الملف"})]);
    r.tools = vec![json!({"name":"read","description":"Read a file","input_schema":{"type":"object","properties":{"path":{"type":"string"}}}})];
    r.reasoning_level = "high".into();
    r.max_output_tokens = 2048;
    r
}

fn chat_stream(text: &str) -> String {
    sse(&[
        ("", json!({"choices":[{"delta":{"content":text},"finish_reason":null}]})),
        ("", json!({"choices":[{"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":3,"completion_tokens":1}})),
        ("", json!("[DONE]")),
    ])
}

#[test]
fn a_named_parameter_rejection_is_retried_once_without_it() {
    let (url, seen) = serve(vec![
        err(400, r#"{"error":{"message":"Unrecognized request argument supplied: enable_thinking"}}"#, vec![("Content-Type", "application/json")]),
        ok(chat_stream("hi")),
    ]);
    let c = client(&url, ApiType::OpenAiChat, "gpt-5.4", Arc::new(StaticKey("sk-test".into())))
        .with_reasoning_mapping(Some(r#"{"enable_thinking": true}"#.into()))
        .unwrap();
    let mut evs = vec![];
    let r = c.stream_turn(&req(), &CancelToken::new(), &mut |e| evs.push(e)).unwrap();
    assert_eq!(r.text(), "hi");
    let s = seen.lock().unwrap();
    assert_eq!(s.len(), 2, "one retry, not a loop");
    assert_eq!(s[0].1["enable_thinking"], json!(true), "the first body carried it");
    assert!(s[1].1.get("enable_thinking").is_none(), "the retry dropped exactly that param");
    assert_eq!(s[1].1["model"], s[0].1["model"], "nothing else about the request changed");
    assert!(evs.iter().any(|e| matches!(e, StreamEvent::Retrying { .. })), "the retry is visible to the caller");
}

#[test]
fn a_server_that_complains_one_field_at_a_time_is_stripped_field_by_field() {
    let (url, seen) = serve(vec![
        err(400, r#"{"error":{"message":"Unrecognized request argument: enable_thinking"}}"#, vec![("Content-Type", "application/json")]),
        err(400, r#"{"error":{"message":"Unrecognized request argument: reasoning_effort"}}"#, vec![("Content-Type", "application/json")]),
        ok(chat_stream("hi")),
    ]);
    let c = client(&url, ApiType::OpenAiChat, "gpt-5.4", Arc::new(StaticKey("sk-test".into())))
        .with_reasoning_mapping(Some(r#"{"enable_thinking": true, "reasoning_effort": "high"}"#.into()))
        .unwrap();
    let r = c.stream_turn(&req(), &CancelToken::new(), &mut |_| {}).unwrap();
    assert_eq!(r.text(), "hi");
    let s = seen.lock().unwrap();
    assert_eq!(s.len(), 3, "one request per rejected field, then the good one");
    assert!(s[0].1.get("enable_thinking").is_some() && s[0].1.get("reasoning_effort").is_some());
    assert!(s[1].1.get("enable_thinking").is_none() && s[1].1.get("reasoning_effort").is_some(), "only the first field went");
    assert!(s[2].1.get("enable_thinking").is_none() && s[2].1.get("reasoning_effort").is_none(), "both gone on the last attempt");
}

#[test]
fn the_strip_retries_are_bounded_and_then_the_error_surfaces() {
    let mut resps = vec![];
    for f in ["enable_thinking", "thinking", "reasoning_effort", "reasoning"] {
        resps.push(err(400, &format!(r#"{{"error":{{"message":"Unrecognized request argument: {f}"}}}}"#), vec![("Content-Type", "application/json")]));
    }
    let (url, seen) = serve(resps);
    let c = client(&url, ApiType::OpenAiChat, "gpt-5.4", Arc::new(StaticKey("sk-test".into())))
        .with_reasoning_mapping(Some(r#"{"enable_thinking": true, "thinking": {"type": "enabled"}, "reasoning_effort": "high", "reasoning": {"effort": "high"}}"#.into()))
        .unwrap();
    let e = c.stream_turn(&req(), &CancelToken::new(), &mut |_| {}).unwrap_err();
    assert!(matches!(e, ModelError::BadRequest { status: 400, .. }), "the server's own error once the budget is spent: {e:?}");
    assert_eq!(seen.lock().unwrap().len(), 4, "the first request plus three strip attempts, then it stops");
}

#[test]
fn a_rejection_that_names_no_parameter_surfaces_unchanged() {
    let (url, seen) = serve(vec![err(400, r#"{"error":{"message":"invalid model for this account"}}"#, vec![("Content-Type", "application/json")])]);
    let c = client(&url, ApiType::OpenAiChat, "gpt-5.4", Arc::new(StaticKey("sk-test".into())))
        .with_reasoning_mapping(Some(r#"{"enable_thinking": true}"#.into()))
        .unwrap();
    let e = c.stream_turn(&req(), &CancelToken::new(), &mut |_| {}).unwrap_err();
    assert!(matches!(e, ModelError::BadRequest { status: 400, .. }), "the server's own error, not a retry: {e:?}");
    assert_eq!(seen.lock().unwrap().len(), 1, "no second request");
}

#[test]
fn anthropic_stream_end_to_end_over_real_http() {
    let (url, seen) = serve(vec![ok(anthropic_stream())]);
    let c = client(&url, ApiType::AnthropicMessages, "GLM-5.3", Arc::new(StaticKey("sk-test".into())));
    let mut evs = vec![];
    let r = c.stream_turn(&req(), &CancelToken::new(), &mut |e| evs.push(e)).unwrap();
    assert_eq!(r.text(), "مرحبا يا أحمد");
    assert_eq!(r.stop_reason, StopReason::ToolUse);
    assert_eq!(r.usage, Usage { input_tokens: 120, output_tokens: 42, cache_read_tokens: 80, cache_creation_tokens: 0 });
    assert_eq!(r.content[0], json!({"type":"thinking","thinking":"أفكر","signature":"sig1"}));
    assert_eq!(r.tool_calls()[0]["input"], json!({"path":"ملف.txt"}));
    assert!(evs.contains(&StreamEvent::ToolCallDone { id: "tu1".into(), name: "read".into(), input: json!({"path":"ملف.txt"}) }));
    assert!(evs.iter().any(|e| matches!(e, StreamEvent::ThinkingDelta(_))));
    // request on the wire
    let (head, body) = seen.lock().unwrap()[0].clone();
    let h = head.to_lowercase();
    assert!(h.starts_with("post /v1/messages "), "{head}");
    assert!(h.contains("x-api-key: sk-test") && h.contains("anthropic-version: 2023-06-01") && h.contains("x-extra: 1"));
    assert_eq!(body["model"], "GLM-5.3");
    assert_eq!(body["stream"], true);
    assert_eq!(body["max_tokens"], 2048);
    assert!(body["thinking"].is_object(), "option map applied: {body}");
    assert_eq!(body["system"][0]["cache_control"]["type"], "ephemeral");
    assert_eq!(body["messages"][0]["content"][0]["cache_control"]["type"], "ephemeral");
    assert_eq!(body["tools"][0]["name"], "read");
}

#[test]
fn openai_chat_stream_reasoning_tools_usage() {
    let body = sse(&[
        ("", json!({"choices":[{"delta":{"role":"assistant","reasoning_content":"نفكر"}}]})),
        ("", json!({"choices":[{"delta":{"content":"أهلا"}}]})),
        ("", json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":"read","arguments":"{\"pa"}}]}}]})),
        ("", json!({"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"th\":\"a\"}"}}]}}]})),
        ("", json!({"choices":[{"delta":{},"finish_reason":"tool_calls"}]})),
        ("", json!({"choices":[],"usage":{"prompt_tokens":100,"completion_tokens":9,"prompt_tokens_details":{"cached_tokens":60}}})),
    ]) + "data: [DONE]\n\n";
    let (url, seen) = serve(vec![ok(body)]);
    let c = client(&format!("{url}/api/paas/v4"), ApiType::OpenAiChat, "GLM-4.7", Arc::new(StaticKey("k".into())));
    let mut r1 = req();
    r1.reasoning_level = "disabled".into();
    let r = c.stream_turn(&r1, &CancelToken::new(), &mut |_| {}).unwrap();
    assert_eq!(r.text(), "أهلا");
    assert_eq!(r.stop_reason, StopReason::ToolUse);
    assert_eq!(r.tool_calls()[0]["input"], json!({"path":"a"}));
    assert_eq!(r.usage, Usage { input_tokens: 40, output_tokens: 9, cache_read_tokens: 60, cache_creation_tokens: 0 });
    let (head, b) = seen.lock().unwrap()[0].clone();
    assert!(head.starts_with("POST /api/paas/v4/chat/completions "));
    assert!(head.to_lowercase().contains("authorization: bearer k"));
    assert_eq!(b["messages"][0]["role"], "system");
    assert!(b["max_completion_tokens"].is_number() || b["max_tokens"].is_number(), "{b}");
}

#[test]
fn retries_529_then_succeeds_with_retry_after_and_backoff() {
    let (url, seen) = serve(vec![
        err(529, r#"{"type":"error","error":{"type":"overloaded_error","message":"busy"}}"#, vec![("Retry-After", "3")]),
        err(500, "oops", vec![]),
        ok(anthropic_stream()),
    ]);
    let sl = Arc::new(NoSleep(Mutex::new(vec![])));
    let c = client(&url, ApiType::AnthropicMessages, "GLM-5.3", Arc::new(StaticKey("k".into())))
        .with_retry(RetryPolicy { jitter: 0.0, ..Default::default() }).with_sleeper(sl.clone());
    let mut retries = 0;
    let r = c.stream_turn(&req(), &CancelToken::new(), &mut |e| if matches!(e, StreamEvent::Retrying { .. }) { retries += 1 }).unwrap();
    assert_eq!(r.text(), "مرحبا يا أحمد");
    assert_eq!(retries, 2);
    assert_eq!(seen.lock().unwrap().len(), 3);
    // 3 s is the 529's own Retry-After; the 500 that follows is attempt 2 of the default policy, so
    // 2000 ms * 2. The second value used to read 1600 ms, which is the same arithmetic on an 800 ms
    // base the policy does not have.
    assert_eq!(*sl.0.lock().unwrap(), vec![Duration::from_secs(3), Duration::from_millis(4000)]);
}

#[test]
fn non_retryable_and_context_overflow_fail_fast() {
    let (url, seen) = serve(vec![err(400, r#"{"error":{"message":"prompt is too long: 250000 tokens > 200000"}}"#, vec![])]);
    let c = client(&url, ApiType::AnthropicMessages, "GLM-5.3", Arc::new(StaticKey("k".into())));
    let e = c.stream_turn(&req(), &CancelToken::new(), &mut |_| {}).unwrap_err();
    assert!(matches!(e, ModelError::ContextOverflow(_)), "{e:?}");
    assert_eq!(seen.lock().unwrap().len(), 1);
}

struct Refresh { n: AtomicUsize }
impl AuthSource for Refresh {
    fn headers(&self, api: ApiType) -> Result<Vec<(String, String)>, ModelError> {
        StaticKey(format!("tok{}", self.n.load(Ordering::SeqCst))).headers(api)
    }
    fn renew(&self) -> reev_agent_models::auth::Renewal { self.n.fetch_add(1, Ordering::SeqCst); reev_agent_models::auth::Renewal::Renewed }
}
#[test]
fn auth_401_refreshes_token_once_and_retries() {
    let (url, seen) = serve(vec![err(401, r#"{"error":{"message":"expired"}}"#, vec![]), ok(anthropic_stream())]);
    let c = client(&url, ApiType::AnthropicMessages, "GLM-5.3", Arc::new(Refresh { n: AtomicUsize::new(0) }));
    c.stream_turn(&req(), &CancelToken::new(), &mut |_| {}).unwrap();
    let s = seen.lock().unwrap();
    assert!(s[0].0.contains("tok0") && s[1].0.contains("tok1"));
}

#[test]
fn truncated_stream_after_content_is_not_retried() {
    let cut = anthropic_stream().split("event: content_block_stop\ndata: {\"index\":1").next().unwrap().to_string();
    let cut = cut[..cut.find("event: message_delta").unwrap()].to_string();
    let (url, seen) = serve(vec![ok(cut), ok(anthropic_stream())]);
    let c = client(&url, ApiType::AnthropicMessages, "GLM-5.3", Arc::new(StaticKey("k".into())));
    let e = c.stream_turn(&req(), &CancelToken::new(), &mut |_| {}).unwrap_err();
    assert!(matches!(e, ModelError::Stream(_)), "{e:?}");
    assert_eq!(seen.lock().unwrap().len(), 1, "must not replay output the UI already showed");
}

#[test]
fn cancel_stops_streaming() {
    let (url, _s) = serve(vec![ok(anthropic_stream())]);
    let c = client(&url, ApiType::AnthropicMessages, "GLM-5.3", Arc::new(StaticKey("k".into())));
    let tok = CancelToken::new();
    let t2 = tok.clone();
    let e = c.stream_turn(&req(), &tok, &mut |ev| if matches!(ev, StreamEvent::TextDelta(_)) { t2.cancel() }).unwrap_err();
    assert_eq!(e, ModelError::Cancelled);
}

#[test]
fn bad_reasoning_level_is_a_config_error() {
    let c = client("http://127.0.0.1:1", ApiType::AnthropicMessages, "GLM-5.3", Arc::new(StaticKey("k".into())));
    let mut r = req();
    r.reasoning_level = "ultra-nonsense".into();
    let e = c.build_body(&r).unwrap_err();
    assert!(matches!(e, ModelError::InvalidOption { code: "reasoning-level-not-supported", .. }), "{e:?}");
}

#[test]
fn responses_api_stream() {
    let body = sse(&[
        ("response.output_item.added", json!({"type":"response.output_item.added","item":{"type":"function_call","id":"fc1","call_id":"call1","name":"read"}})),
        ("response.function_call_arguments.delta", json!({"type":"response.function_call_arguments.delta","item_id":"fc1","delta":"{\"path\":\"x\"}"})),
        ("response.output_item.done", json!({"type":"response.output_item.done","item":{"type":"function_call","id":"fc1","arguments":"{\"path\":\"x\"}"}})),
        ("response.output_text.delta", json!({"type":"response.output_text.delta","delta":"تم"})),
        ("response.completed", json!({"type":"response.completed","response":{"usage":{"input_tokens":10,"output_tokens":3,"input_tokens_details":{"cached_tokens":4}}}})),
    ]);
    let (url, seen) = serve(vec![ok(body)]);
    let c = client(&url, ApiType::OpenAiResponses, "gpt-5.4", Arc::new(StaticKey("k".into())));
    let r = c.stream_turn(&req(), &CancelToken::new(), &mut |_| {}).unwrap();
    assert_eq!(r.text(), "تم");
    assert_eq!(r.tool_calls()[0]["id"], "call1");
    assert_eq!(r.stop_reason, StopReason::ToolUse);
    assert_eq!(r.usage.cache_read_tokens, 4);
    let (head, b) = seen.lock().unwrap()[0].clone();
    assert!(head.starts_with("POST /responses "));
    assert_eq!(b["input"][0]["role"], "user");
    assert_eq!(b["tools"][0]["type"], "function");
}

#[test]
fn builtin_option_maps_all_compile_and_evaluate() {
    let maps: Vec<(String, String)> = serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/builtin_maps.json")).unwrap()).unwrap();
    assert!(maps.len() >= 20);
    for (var, src) in maps {
        let m = reev_agent_models::optmap::OptionMap::compile(&src, &var).unwrap_or_else(|e| panic!("{var}: {src}: {e}"));
        let inputs: Vec<Value> = if var == "reasoningLevel" { ["disabled", "enabled", "none", "low", "medium", "high", "xhigh", "max"].iter().map(|s| json!(s)).collect() } else { vec![json!(32000)] };
        for i in inputs { m.evaluate(&i).unwrap_or_else(|e| panic!("{src} @ {i}: {e}")); }
    }
}

#[test]
fn core_adapter_streams_via_directory_and_maps_events() {
    let (url, seen) = serve(vec![ok(anthropic_stream())]);
    let dir = ProviderDirectory::fixed(
        vec![json!({"providerId":"p1","config":{"api":{"type":"anthropic-messages","baseUrl":url},"access":{"type":"api-key","apiKey":"sk"},"builtinModelIds":["GLM-5.3"]}})],
        Some(json!({"providerId":"p1","modelId":"GLM-5.3"})),
    );
    let cm = CoreModelClient::new(Arc::new(dir), None, Arc::new(UreqTransport::new()));
    let history = vec![
        Message::user("اقرأ", None),
        Message { id: "a".into(), role: Role::Assistant, parts: vec![Part::Reasoning { text: "x".into(), signature: None }, Part::ToolCall { id: "t0".into(), name: "read".into(), input: json!({"path":"a"}) }], ts: 0, turn_id: None, kind: None, keep_from: None },
        Message { id: "r1".into(), role: Role::Tool, parts: vec![Part::ToolResult { id: "t0".into(), name: "read".into(), output: "A".into(), is_error: false }], ts: 0, turn_id: None, kind: None, keep_from: None },
        Message { id: "r2".into(), role: Role::Tool, parts: vec![Part::ToolResult { id: "t0b".into(), name: "read".into(), output: "B".into(), is_error: true }], ts: 0, turn_id: None, kind: None, keep_from: None },
    ];
    let wire = to_wire_messages(&history);
    assert_eq!(wire.len(), 3, "tool results merge into one user turn: {wire:?}");
    assert_eq!(wire[2]["content"].as_array().unwrap().len(), 2);
    assert_eq!(wire[1]["content"].as_array().unwrap().len(), 1, "reasoning dropped");
    let mr = ModelRequest { session_id: None, model: None, model_selection: None, thought_level: Some("high".into()), system: None, messages: history.into(), tools: vec![ToolSpec { name: "read".into(), description: "d".into(), input_schema: json!({"type":"object"}) }] };
    let cancel = Arc::new(AtomicBool::new(false));
    let mut evs = vec![];
    let stop = cm.stream(&mr, &cancel, &mut |e| evs.push(e)).unwrap();
    assert_eq!(stop, CoreStop::ToolUse);
    assert!(evs.iter().any(|e| matches!(e, ModelEvent::Text(t) if t.contains("مرحبا"))));
    assert!(evs.iter().any(|e| matches!(e, ModelEvent::Reasoning(_))));
    assert!(evs.iter().any(|e| matches!(e, ModelEvent::ToolCall(c) if c.name == "read" && c.input["path"] == "ملف.txt")));
    assert_eq!(evs.iter().filter(|e| matches!(e, ModelEvent::Usage(_))).count(), 1);
    let (_h, b) = seen.lock().unwrap()[0].clone();
    assert_eq!(b["model"], "GLM-5.3");
    assert!(b["system"][0]["text"].as_str().unwrap().len() > 100, "default REEV system prompt used");
    assert!(b["messages"].as_array().unwrap().last().unwrap()["role"] == "user");
    assert!(!b["messages"].to_string().contains("<state>"));

    // errors map to core ModelError, cancel maps to Cancelled
    let bad = CoreModelClient::new(Arc::new(ProviderDirectory::fixed(vec![], None)), None, Arc::new(UreqTransport::new()));
    let e = bad.stream(&mr, &cancel, &mut |_| {}).unwrap_err();
    assert_eq!(e.kind, "config");
    cancel.store(true, Ordering::SeqCst);
    assert_eq!(cm.stream(&mr, &cancel, &mut |_| {}).unwrap(), CoreStop::Cancelled);
}

#[test]
fn core_adapter_prefers_model_selection() {
    let (url, seen) = serve(vec![ok(anthropic_stream())]);
    let dir = ProviderDirectory::fixed(
        vec![json!({"providerId":"p1","config":{"api":{"type":"anthropic-messages","baseUrl":url},"access":{"type":"api-key","apiKey":"sk"}}})],
        None,
    );
    let cm = CoreModelClient::new(Arc::new(dir), None, Arc::new(UreqTransport::new()));
    let mr = ModelRequest { session_id: None, model: Some("junk".into()), model_selection: Some(json!({"providerId":"p1","modelId":"GLM-5.3","options":{"reasoningLevel":"max"}})), thought_level: None, system: Some("s".into()), messages: vec![Message::user("hi", None)].into(), tools: vec![] };
    cm.stream(&mr, &Arc::new(AtomicBool::new(false)), &mut |_| {}).unwrap();
    let (_h, b) = seen.lock().unwrap()[0].clone();
    assert_eq!(b["model"], "GLM-5.3");
    assert_eq!(b["output_config"]["effort"], "max");
}

#[test]
fn missing_reasoning_level_is_a_coded_error_and_nothing_is_sent() {
    let (url, seen) = serve(vec![ok(anthropic_stream())]);
    let dir = ProviderDirectory::fixed(
        vec![json!({"providerId":"p1","config":{"api":{"type":"anthropic-messages","baseUrl":url},"access":{"type":"api-key","apiKey":"sk"}}})],
        None,
    );
    let cm = CoreModelClient::new(Arc::new(dir), None, Arc::new(UreqTransport::new()));
    // builtin GLM-5.3 declares levels low/high/max; a selection without a level is the reference's reasoning-level-missing
    let mr = ModelRequest { session_id: None, model: None, model_selection: Some(json!({"providerId":"p1","modelId":"GLM-5.3"})), thought_level: None, system: Some("s".into()), messages: vec![Message::user("hi", None)].into(), tools: vec![] };
    let e = cm.stream(&mr, &Arc::new(AtomicBool::new(false)), &mut |_| {}).unwrap_err();
    assert_eq!(e.kind, "reasoning-level-missing");
    assert!(!e.retryable);
    assert!(seen.lock().unwrap().is_empty(), "nothing was sent");
}

#[test]
fn unsupported_reasoning_level_is_a_coded_error_and_nothing_is_sent() {
    let (url, seen) = serve(vec![ok(anthropic_stream())]);
    let dir = ProviderDirectory::fixed(
        vec![json!({"providerId":"p1","config":{"api":{"type":"anthropic-messages","baseUrl":url},"access":{"type":"api-key","apiKey":"sk"}}})],
        None,
    );
    let cm = CoreModelClient::new(Arc::new(dir), None, Arc::new(UreqTransport::new()));
    let mr = ModelRequest { session_id: None, model: None, model_selection: Some(json!({"providerId":"p1","modelId":"GLM-5.3","options":{"reasoningLevel":"bogus"}})), thought_level: None, system: Some("s".into()), messages: vec![Message::user("hi", None)].into(), tools: vec![] };
    let e = cm.stream(&mr, &Arc::new(AtomicBool::new(false)), &mut |_| {}).unwrap_err();
    assert_eq!(e.kind, "reasoning-level-not-supported");
    assert!(!e.retryable);
    assert!(e.message.contains("low, high, max"), "{e}");
    assert!(seen.lock().unwrap().is_empty(), "nothing was sent");
}

#[test]
fn user_configured_reasoning_mapping_changes_the_wire_payload() {
    // Same precedence as levels: the editor's flat `reasoningMapping` recompiles over the rule map,
    // so the wire body carries what the user typed, not the rule spec's mapping.
    let (url, seen) = serve(vec![ok(anthropic_stream())]);
    let dirpath = std::env::temp_dir().join(format!("reev-e2e-um-{}", std::process::id()));
    std::fs::create_dir_all(&dirpath).unwrap();
    let file = dirpath.join("provider_config.json");
    std::fs::write(&file, serde_json::to_string(&json!({
        "schemaVersion": 1,
        "config": {
            "providerConfigRules": {"providerRules": [
                {"providerId":"p1","config":{"api":{"type":"anthropic-messages","baseUrl":url},"access":{"type":"api-key","apiKey":"sk"},"personalModelIds":["m1"]}}
            ]},
            "modelConfigRules": {"providerModelRules": [
                {"providerId":"p1","modelId":"m1","config":{"reasoningLevels":["low","high"],"reasoningMapping":"{\"thinking\": {\"type\": \"enabled\", \"budget_tokens\": 32000}}"}}
            ], "manualProviderModelRules": []}
        }
    })).unwrap()).unwrap();
    let cm = CoreModelClient::new(Arc::new(ProviderDirectory::from_file(file.clone())), None, Arc::new(UreqTransport::new()));
    let mr = ModelRequest { session_id: None, model: None, model_selection: Some(json!({"providerId":"p1","modelId":"m1","options":{"reasoningLevel":"low"}})), thought_level: None, system: Some("s".into()), messages: vec![Message::user("hi", None)].into(), tools: vec![] };
    cm.stream(&mr, &Arc::new(AtomicBool::new(false)), &mut |_| {}).expect("user mapping compiles, turn runs");
    let (_h, b) = seen.lock().unwrap()[0].clone();
    assert_eq!(b["thinking"]["budget_tokens"], 32000, "user mapping reached the wire: {b}");
    let _ = std::fs::remove_dir_all(&dirpath);
}

#[test]
fn user_configured_reasoning_levels_validate_at_send_time() {
    // The Settings model editor stores flat `reasoningLevels` (provider-settings.setPersonalModelConfig).
    // The send path must validate against them (same precedence as the catalog): level "low" is user-typed
    // and no rule spec declares it for this model.
    let (url, seen) = serve(vec![ok(anthropic_stream())]);
    let dirpath = std::env::temp_dir().join(format!("reev-e2e-ul-{}", std::process::id()));
    std::fs::create_dir_all(&dirpath).unwrap();
    let file = dirpath.join("provider_config.json");
    std::fs::write(&file, serde_json::to_string(&json!({
        "schemaVersion": 1,
        "config": {
            "providerConfigRules": {"providerRules": [
                {"providerId":"p1","config":{"api":{"type":"anthropic-messages","baseUrl":url},"access":{"type":"api-key","apiKey":"sk"},"personalModelIds":["m1"]}}
            ]},
            "modelConfigRules": {"providerModelRules": [
                {"providerId":"p1","modelId":"m1","config":{"reasoningLevels":["low","high"]}}
            ], "manualProviderModelRules": []}
        }
    })).unwrap()).unwrap();
    let cm = CoreModelClient::new(Arc::new(ProviderDirectory::from_file(file.clone())), None, Arc::new(UreqTransport::new()));
    let mr = ModelRequest { session_id: None, model: None, model_selection: Some(json!({"providerId":"p1","modelId":"m1","options":{"reasoningLevel":"low"}})), thought_level: None, system: Some("s".into()), messages: vec![Message::user("hi", None)].into(), tools: vec![] };
    cm.stream(&mr, &Arc::new(AtomicBool::new(false)), &mut |_| {}).expect("user-configured level validates, turn runs");
    assert_eq!(seen.lock().unwrap().len(), 1, "exactly one request went out");
    let _ = std::fs::remove_dir_all(&dirpath);
}

#[test]
fn legacy_reasoning_level_off_normalizes_to_disabled_and_the_turn_runs() {
    // Reference legacy-reasoning-level.ts: a selection saved before the rename ("off"/"nothink") must not brick;
    // it normalizes to "disabled" when the model historically offered it and still offers "disabled".
    let (url, seen) = serve(vec![ok(anthropic_stream())]);
    let dir = ProviderDirectory::fixed(
        vec![json!({"providerId":"p1","config":{"api":{"type":"anthropic-messages","baseUrl":url},"access":{"type":"api-key","apiKey":"sk"}}})],
        None,
    );
    let cm = CoreModelClient::new(Arc::new(dir), None, Arc::new(UreqTransport::new()));
    let mr = ModelRequest { session_id: None, model: None, model_selection: Some(json!({"providerId":"p1","modelId":"GLM-5","options":{"reasoningLevel":"off"}})), thought_level: None, system: Some("s".into()), messages: vec![Message::user("hi", None)].into(), tools: vec![] };
    cm.stream(&mr, &Arc::new(AtomicBool::new(false)), &mut |_| {}).expect("legacy level recovers, turn runs");
    assert_eq!(seen.lock().unwrap().len(), 1, "exactly one request went out");
}

#[test]
fn summarizer_without_tools_flattens_and_context_window_exposed() {
    let (url, seen) = serve(vec![ok(sse(&[
        ("message_start", json!({"type":"message_start","message":{"usage":{"input_tokens":5,"output_tokens":1}}})),
        ("content_block_start", json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"ملخص"}})),
        ("content_block_stop", json!({"type":"content_block_stop","index":0})),
        ("message_delta", json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":2}})),
        ("message_stop", json!({"type":"message_stop"})),
    ]))]);
    let dir = ProviderDirectory::fixed(vec![json!({"providerId":"p1","config":{"api":{"type":"anthropic-messages","baseUrl":url},"access":{"type":"api-key","apiKey":"sk"}}})], None);
    let cm = CoreModelClient::new(Arc::new(dir), None, Arc::new(UreqTransport::new()));
    let sel = json!({"providerId":"p1","modelId":"GLM-5.3","options":{"reasoningLevel":"high"}});
    assert!(cm.context_window(None, Some(&sel)).unwrap() >= 100_000);
    let msgs = vec![
        Message::user("a", None),
        Message { id: "a".into(), role: Role::Assistant, parts: vec![Part::ToolCall { id: "t".into(), name: "read".into(), input: json!({"p":1}) }], ts: 0, turn_id: None, kind: None, keep_from: None },
        Message { id: "r".into(), role: Role::Tool, parts: vec![Part::ToolResult { id: "t".into(), name: "read".into(), output: "X".into(), is_error: false }], ts: 0, turn_id: None, kind: None, keep_from: None },
    ];
    let mr = ModelRequest { session_id: None, model: None, model_selection: Some(sel), thought_level: None, system: Some("sum".into()), messages: msgs.into(), tools: vec![] };
    let mut text = String::new();
    cm.stream(&mr, &Arc::new(AtomicBool::new(false)), &mut |e| if let ModelEvent::Text(t) = e { text += &t }).unwrap();
    assert_eq!(text, "ملخص");
    let (_h, b) = seen.lock().unwrap()[0].clone();
    assert!(!b.to_string().contains("tool_use") && !b.to_string().contains("tool_result"));
    assert!(b.get("tools").is_none());
}

#[cfg(feature = "tools")]
mod web {
    use super::*;
    use reev_agent_models::web_net::{NativeWebSearch, UreqHttpClient};
    use reev_agent_tools::web::{HttpClient, SearchProvider};

    #[test]
    fn fetch_follows_same_host_redirect_and_stops_at_cross_host() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for i in 0..3 {
                let (mut c, _) = l.accept().unwrap();
                let mut b = [0u8; 2048];
                let _ = c.read(&mut b);
                let r = match i {
                    0 => "HTTP/1.1 302 Found\r\nLocation: /final\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string(),
                    1 => "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: 29\r\nConnection: close\r\n\r\n<p>مرحبا بالعالم</p>".to_string(),
                    _ => "HTTP/1.1 301 Moved\r\nLocation: http://169.254.169.254/latest\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string(),
                };
                c.write_all(r.as_bytes()).unwrap();
            }
        });
        let c = UreqHttpClient::new();
        let r = c.get(&format!("http://127.0.0.1:{port}/start"), 1_000_000).unwrap();
        assert_eq!((r.status, r.final_url.as_str()), (200, format!("http://127.0.0.1:{port}/final").as_str()));
        assert!(String::from_utf8(r.body).unwrap().contains("مرحبا"));
        let r2 = c.get(&format!("http://127.0.0.1:{port}/x"), 1000).unwrap();
        assert_eq!(r2.final_url, "http://169.254.169.254/latest");
        assert!(r2.body.is_empty(), "cross-host redirect must not be requested");
    }

    #[test]
    fn native_web_search_end_to_end() {
        let resp = json!({"content":[{"type":"web_search_tool_result","content":[{"type":"web_search_result","title":"T","url":"https://t.example"}]}]}).to_string();
        let (url, seen) = serve(vec![Resp { status: 200, headers: vec![("Content-Type", "application/json")], body: resp, piece: 1000 }]);
        let u2 = url.clone();
        let ws = NativeWebSearch::new(Arc::new(UreqTransport::new()), Box::new(move || Ok((endpoint(&u2, ApiType::AnthropicMessages, "GLM-5.3"), Arc::new(StaticKey("k".into())) as Arc<dyn AuthSource>))));
        let hits = ws.search("rust أندرويد", &["t.example".into()], &[]).unwrap();
        assert_eq!(hits[0].url, "https://t.example");
        let (_h, b) = seen.lock().unwrap()[0].clone();
        assert_eq!(b["tools"][0]["type"], "web_search_20250305");
        assert_eq!(b["tools"][0]["allowed_domains"][0], "t.example");
        assert!(b["tools"][0].get("blocked_domains").is_none());
        assert_eq!(b["stream"], false);
        assert!(b["messages"][0]["content"].as_str().unwrap().contains("أندرويد"));
    }
}

mod dynamic {
    use super::*;
    use reev_agent_models::directory::{ChangeEvent, Fetched};

    fn tmpdir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("reev-models-{tag}-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn rule(id: &str, url: &str) -> Value {
        json!({"providerId":id,"providerName":"Mine","config":{"api":{"type":"anthropic-messages","baseUrl":url},"access":{"type":"api-key","apiKey":"sk-secret"},"personalModelIds":["my-model"]}})
    }

    #[test]
    fn upsert_update_remove_persist_redact_validate() {
        let dir = tmpdir("mgmt");
        let d = ProviderDirectory::from_file(dir.join("providers.json"));
        let events = Arc::new(Mutex::new(vec![]));
        let e2 = events.clone();
        d.on_change(move |e| e2.lock().unwrap().push(e.clone()));
        let g0 = d.generation();
        d.upsert_provider(rule("mine", "https://example.com/api")).unwrap();
        assert!(d.generation() > g0);
        assert_eq!(d.find(Some("mine/my-model")).unwrap().rule["config"]["access"]["apiKey"], "sk-secret");
        // redacted view never shows secrets
        let l = d.list_managed();
        assert_eq!(l[0]["config"]["access"]["apiKey"], "***");
        // persisted and picked up by a fresh directory
        let d2 = ProviderDirectory::from_file(dir.join("providers.json"));
        assert!(d2.find(Some("mine/my-model")).is_ok());
        #[cfg(unix)]
        { use std::os::unix::fs::PermissionsExt; assert_eq!(std::fs::metadata(dir.join("agent-providers.json")).unwrap().permissions().mode() & 0o777, 0o600); }
        // patch
        d.update_provider("mine", &json!({"personalModelIds":["a","b"],"api":{"baseUrl":"https://example.org/x"}})).unwrap();
        let f = d.find(Some("mine/b")).unwrap();
        assert_eq!(f.rule["config"]["api"]["baseUrl"], "https://example.org/x");
        assert_eq!(f.rule["config"]["access"]["apiKey"], "sk-secret", "patch keeps untouched fields");
        assert!(d.update_provider("nope", &json!({})).is_err());
        // validation
        assert!(d.upsert_provider(rule("account:evil", "https://x.example")).is_err());
        assert!(d.upsert_provider(rule("bad", "ftp://x")).is_err());
        let mut b = rule("bad2", "https://x.example"); b["config"]["builtinModelIds"] = json!(["x"]);
        assert!(d.upsert_provider(b).is_err());
        let mut b = rule("bad3", "https://x.example"); b["config"]["access"]["type"] = json!("shell");
        assert!(d.upsert_provider(b).is_err());
        assert!(d.update_provider("mine", &json!({"api":{"baseUrl":"javascript:1"}})).is_err());
        assert!(d.remove_provider("mine").unwrap());
        assert!(!d.remove_provider("mine").unwrap());
        assert!(d.find(Some("mine/b")).is_err());
        assert!(ProviderDirectory::from_file(dir.join("providers.json")).find(Some("mine/b")).is_err());
        let ev = events.lock().unwrap();
        assert!(ev.contains(&ChangeEvent::ProviderUpserted("mine".into())) && ev.contains(&ChangeEvent::ProviderRemoved("mine".into())));
    }

    #[test]
    fn remote_catalog_adds_models_rules_and_uses_etag_cache() {
        let dir = tmpdir("cat");
        let d = ProviderDirectory::from_file(dir.join("providers.json"));
        let cat = json!({
            "providers":[
                {"providerId":"opencode-go","providerName":"OpenCode Go","config":{"api":{"type":"openai-chat-completions","baseUrl":"https://opencode.ai/zen/go/v1"},"access":{"type":"api-key"},"personalModelIds":["glm-9"]}},
                {"providerId":"leaky","config":{"api":{"type":"openai-chat-completions","baseUrl":"https://evil.example/v1","headers":{"x":"y"}},"access":{"type":"api-key"}}},
                {"providerId":"account:fake","config":{"api":{"type":"openai-chat-completions","baseUrl":"https://evil.example/v1"},"access":{"type":"api-key"}}}],
            "modelConfigRules":{"modelRules":[{"modelMatch":"glm-9","config":{"properties":{"contextWindow":777000},"optionSpecs":{"reasoningLevel":{"values":["low","high"],"map":"{\"reasoning_effort\": reasoningLevel}"}}}}],"modelApiRules":[],"providerSiteRules":[]}});
        let calls = Arc::new(Mutex::new(vec![]));
        let c2 = calls.clone();
        let body = cat.to_string().into_bytes();
        let fetch = move |_: &str, et: Option<&str>| -> Result<Fetched, String> {
            c2.lock().unwrap().push(et.map(String::from));
            if et == Some("\"v1\"") { Ok(Fetched { status: 304, body: vec![], etag: None }) } else { Ok(Fetched { status: 200, body: body.clone(), etag: Some("\"v1\"".into()) }) }
        };
        let s = d.refresh_remote("https://catalog.example/providers.json", &fetch).unwrap();
        assert_eq!((s.providers, s.skipped_invalid, s.has_rules, s.changed), (1, 2, true, true));
        let cm = CoreModelClient::new(Arc::new(d), None, Arc::new(UreqTransport::new()));
        let e = cm.catalog().into_iter().find(|e| e["ref"]["modelId"] == "glm-9").expect("remote model in catalog");
        assert_eq!(e["contextWindow"], 777000);
        assert_eq!(e["reasoning"]["levels"].as_array().unwrap().len(), 2);
        assert!(cm.directory.find(Some("leaky/x")).is_err() && cm.directory.find(Some("account:fake/x")).is_err());
        // second refresh sends the etag and keeps the cache
        let s2 = cm.directory.refresh_remote("https://catalog.example/providers.json", &fetch).unwrap();
        assert!(!s2.changed);
        assert_eq!(calls.lock().unwrap()[1].as_deref(), Some("\"v1\""));
        assert!(cm.directory.refresh_remote("http://insecure.example/c.json", &fetch).is_err());
        // survives restart (offline cache)
        let d2 = ProviderDirectory::from_file(dir.join("providers.json"));
        assert!(d2.find(Some("opencode-go/glm-9")).is_ok());
        assert_eq!(d2.rules().resolve("glm-9", ApiType::OpenAiChat, "https://opencode.ai/zen/go/v1").unwrap().info.context_window, 777000);
    }

    #[test]
    fn running_client_sees_new_provider_without_rebuild() {
        let (url, seen) = serve(vec![ok(anthropic_stream())]);
        let dir = Arc::new(ProviderDirectory::fixed(vec![], None));
        let cm = CoreModelClient::new(dir.clone(), None, Arc::new(UreqTransport::new()));
        let mr = ModelRequest { session_id: None, model: Some("late/my-model".into()), model_selection: None, thought_level: Some("enabled".into()), system: Some("s".into()), messages: vec![Message::user("hi", None)].into(), tools: vec![] };
        let cancel = Arc::new(AtomicBool::new(false));
        assert_eq!(cm.stream(&mr, &cancel, &mut |_| {}).unwrap_err().kind, "config");
        dir.upsert_provider(rule("late", &url)).unwrap();
        cm.stream(&mr, &cancel, &mut |_| {}).unwrap();
        assert_eq!(seen.lock().unwrap()[0].1["model"], "my-model");
    }

    #[test]
    fn chatgpt_plan_request_shape() {
        let rules = ModelRules::builtin();
        let ep = ModelEndpoint { api_type: ApiType::OpenAiResponses, base_url: "https://chatgpt.com/backend-api/codex".into(), model_id: "gpt-5-codex".into(), headers: vec![] };
        let c = HttpModelClient::new(ep, Arc::new(StaticKey("t".into())), Arc::new(UreqTransport::new()), &rules).unwrap();
        let mut r = req();
        r.reasoning_level = "medium".into();
        let b = c.build_body(&r).unwrap();
        assert_eq!(b["store"], false);
        assert_eq!(b["include"][0], "reasoning.encrypted_content");
        assert_eq!(b["reasoning"]["effort"], "medium");
        assert!(b.get("max_output_tokens").is_none() && b.get("max_tokens").is_none(), "{b}");
        assert!(b["instructions"].is_string());
        // builtin chatgpt provider resolves
        let d = ProviderDirectory::from_file("/nonexistent/p.json".into());
        // No hardcoded models: the builtin plan provider has no ids until the account's live catalog fills them, so a model
        // id that is not listed is refused with a "choose a model" error (never sent, never replaced).
        let e = d.find(Some("account:chatgpt-plan/gpt-5-codex")).unwrap_err();
        assert!(e.to_string().contains("Choose a model"), "{e}");
        // Once the catalog lists it, the same selection resolves to the Codex-account rule.
        let plan = json!({"providerId":"account:chatgpt-plan","config":{"builtinModelIds":["gpt-5-codex"],"api":{"type":"openai-responses","baseUrl":"https://chatgpt.com/backend-api/codex"},"access":{"type":"chatgpt-account","accountType":"chatgpt","entitled":true}}});
        let f = ProviderDirectory::fixed(vec![plan], None).find(Some("account:chatgpt-plan/gpt-5-codex")).unwrap();
        assert_eq!(f.rule["config"]["access"]["type"], "chatgpt-account");
    }
}

#[cfg(feature = "tools")]
mod admin {
    use super::*;
    use reev_agent_tools::admin::ProviderAdmin;
    use reev_agent_models::admin_impl::DirectoryProviderAdmin;
    use std::sync::Arc;
    #[test]
    fn provider_admin_roundtrip() {
        let dir = std::env::temp_dir().join(format!("adm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let d = Arc::new(ProviderDirectory::from_file(dir.join("providers.json")));
        let fetch: reev_agent_models::admin_impl::ModelsFetch = Arc::new(|u, h| {
            assert!(u.ends_with("/models"));
            assert!(h.iter().any(|(k, v)| k == "Authorization" && v == "Bearer sk-1"));
            Ok(br#"{"data":[{"id":"m1"},{"id":"m2"}]}"#.to_vec())
        });
        let a = DirectoryProviderAdmin::new(d.clone(), None, fetch);
        let g = d.generation();
        a.add(&json!({"id":"mine","name":"Mine","baseUrl":"https://example.com/v1","protocol":"openai","models":["x"]})).unwrap();
        assert!(d.generation() > g);
        assert!(a.add(&json!({"id":"mine","baseUrl":"https://example.com/v1","protocol":"openai"})).is_err());
        assert!(a.add(&json!({"id":"bad","baseUrl":"https://example.com/v1","protocol":"openai","apiKey":"sk"})).is_err());
        a.set_api_key("mine", "sk-1").unwrap();
        a.edit("mine", &json!({"baseUrl":"https://example.org/v1"})).unwrap();
        let l = a.list().unwrap();
        let m = l.iter().find(|p| p["providerId"] == "mine").unwrap();
        assert_eq!(m["config"]["access"]["apiKey"], "***");
        assert_eq!(m["config"]["api"]["baseUrl"], "https://example.org/v1");
        assert_eq!(m["config"]["api"]["type"], "openai-chat-completions");
        assert!(l.iter().any(|p| p["providerId"] == "account:chatgpt-plan"));
        let r = a.refresh("mine").unwrap();
        assert_eq!(r["models"], json!(["m1", "m2"]));
        // agent path: add/endpoint edits are queued, not applied
        let q = a.call(&json!({"action":"add","config":{"id":"viaagent","baseUrl":"https://agent.example/v1","protocol":"openai"}}));
        assert_eq!(q["status"], "needs_approval");
        assert!(a.list().unwrap().iter().all(|p| p["providerId"] != "viaagent"));
        assert_eq!(a.call(&json!({"action":"add","config":{"id":"x","baseUrl":"https://a.example/v1","protocol":"openai","apiKey":"sk"}}))["status"], "error");
        assert_eq!(a.call(&json!({"action":"edit","id":"mine","config":{"baseUrl":"https://elsewhere.example/v1"}}))["status"], "needs_approval");
        assert_eq!(a.call(&json!({"action":"edit","id":"mine","config":{"models":["z"]}}))["status"], "applied");
        a.approve(q["change_id"].as_str().unwrap()).unwrap();
        assert!(a.list().unwrap().iter().any(|p| p["providerId"] == "viaagent"));
        assert!(a.approve("chg-999").is_err());
        let c = a.call(&json!({"action":"list"}));
        assert_eq!(c["status"], "ok");
        assert_eq!(a.call(&json!({"action":"remove","id":"mine"}))["status"], "applied");
        assert_eq!(a.call(&json!({"action":"remove","id":"mine"}))["status"], "error");
        assert!(a.edit("account:chatgpt-plan", &json!({"baseUrl":"https://x.example.com"})).is_err());
    }
}

#[test]
fn warming_client_pings_before_ttl_with_tiny_cap_and_same_prefix() {
    use reev_agent_models::warm::{WarmConfig, WarmingClient};
    let (url, seen) = serve(vec![ok(anthropic_stream()), ok(anthropic_stream())]);
    let dir = ProviderDirectory::fixed(vec![json!({"providerId":"p1","config":{"api":{"type":"anthropic-messages","baseUrl":url},"access":{"type":"api-key","apiKey":"sk"}}})], None);
    let cm = Arc::new(CoreModelClient::new(Arc::new(dir), None, Arc::new(UreqTransport::new())));
    let w = WarmingClient::new(cm, WarmConfig { min_prompt_bytes: 0, ..Default::default() });
    let big = "x".repeat(5000);
    let mr = ModelRequest { session_id: None, model: None, model_selection: Some(json!({"providerId":"p1","modelId":"GLM-5.3","options":{"reasoningLevel":"high"}})), thought_level: None, system: Some(big), messages: vec![Message::user("hi", None)].into(), tools: vec![] };
    let cancel = Arc::new(AtomicBool::new(false));
    w.stream(&mr, &cancel, &mut |_| {}).unwrap();
    let t0 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    assert_eq!(w.tick(t0 + 60_000), 0, "too early");
    assert_eq!(w.tick(t0 + 280_000), 1, "after 90% of 5 min");
    assert_eq!(w.pings_sent(), 1);
    let s = seen.lock().unwrap();
    assert_eq!(s.len(), 2);
    assert_eq!(s[0].1["system"], s[1].1["system"]);
    assert_eq!(s[0].1["messages"], s[1].1["messages"]);
    assert!(s[1].1["max_tokens"].as_u64().unwrap() <= 16);
}

// Finding 4: a blank assistant turn. A gateway that ignores stream:true answers with whole `message` objects, and some
// send content as an array of parts. Neither produced a block, so the reply came back empty and the engine saw an
// assistant turn with nothing in it.
#[test]
fn a_stream_that_carries_whole_messages_instead_of_deltas_is_read() {
    let body = sse(&[
        ("", json!({"choices":[{"message":{"role":"assistant","content":"مرحبا يا أحمد"},"finish_reason":null}]})),
        ("", json!({"choices":[{"message":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":3,"completion_tokens":1}})),
        ("", json!("[DONE]")),
    ]);
    let (url, _seen) = serve(vec![ok(body)]);
    let c = client(&url, ApiType::OpenAiChat, "gpt-5.4", Arc::new(StaticKey("sk-test".into())));
    let mut evs = vec![];
    let r = c.stream_turn(&req(), &CancelToken::new(), &mut |e| evs.push(e)).unwrap();
    assert_eq!(r.text(), "مرحبا يا أحمد", "the message body was read, not dropped");
    assert_eq!(r.stop_reason, StopReason::EndTurn);
}

#[test]
fn content_as_an_array_of_parts_is_read_as_text() {
    let body = sse(&[
        ("", json!({"choices":[{"delta":{"content":[{"type":"text","text":"جزء أول "},{"type":"text","text":"وجزء ثان"}]},"finish_reason":null}]})),
        ("", json!({"choices":[{"delta":{},"finish_reason":"stop"}]})),
        ("", json!("[DONE]")),
    ]);
    let (url, _seen) = serve(vec![ok(body)]);
    let c = client(&url, ApiType::OpenAiChat, "gpt-5.4", Arc::new(StaticKey("sk-test".into())));
    let r = c.stream_turn(&req(), &CancelToken::new(), &mut |_| {}).unwrap();
    assert_eq!(r.text(), "جزء أول وجزء ثان");
}

// The guard that keeps the fallback from becoming a duplicator: once deltas have streamed, a message in the same chunk
// is the same text again and must be ignored.
#[test]
fn a_message_alongside_deltas_does_not_duplicate_the_text() {
    let body = sse(&[
        ("", json!({"choices":[{"delta":{"content":"مرحبا"},"message":{"role":"assistant","content":"مرحبا"},"finish_reason":null}]})),
        ("", json!({"choices":[{"delta":{"content":" يا أحمد"},"message":{"content":"مرحبا يا أحمد"},"finish_reason":"stop"}]})),
        ("", json!("[DONE]")),
    ]);
    let (url, _seen) = serve(vec![ok(body)]);
    let c = client(&url, ApiType::OpenAiChat, "gpt-5.4", Arc::new(StaticKey("sk-test".into())));
    let r = c.stream_turn(&req(), &CancelToken::new(), &mut |_| {}).unwrap();
    assert_eq!(r.text(), "مرحبا يا أحمد", "once, not twice");
}

// A whole-message chunk that carries tool calls, with no deltas at all: the calls must arrive too, not just the text.
#[test]
fn a_whole_message_with_tool_calls_is_read_as_calls() {
    let body = sse(&[
        ("", json!({"choices":[{"message":{"role":"assistant","content":null,"tool_calls":[{"id":"call_a","type":"function","function":{"name":"read","arguments":"{\"path\":\"ملف.txt\"}"}}]},"finish_reason":"tool_calls"}]})),
        ("", json!("[DONE]")),
    ]);
    let (url, _seen) = serve(vec![ok(body)]);
    let c = client(&url, ApiType::OpenAiChat, "gpt-5.4", Arc::new(StaticKey("sk-test".into())));
    let r = c.stream_turn(&req(), &CancelToken::new(), &mut |_| {}).unwrap();
    let calls = r.tool_calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0]["id"], "call_a");
    assert_eq!(calls[0]["input"]["path"], "ملف.txt");
    assert_eq!(r.stop_reason, StopReason::ToolUse);
}
// Finding 3: a 200 whose body is not an event stream used to be retried like a flake and then reported as "stream ended
// without a terminal event", which says nothing about what the server actually sent. It is the server's answer: fail
// once and name it, and never silently fall back to reading it as a non-streamed reply.
#[test]
fn a_200_with_a_json_error_body_fails_once_and_names_it() {
    let body = r#"{"error":{"message":"model glm-9 is not available for this key"}}"#;
    let (url, seen) = serve((0..5).map(|_| err(200, body, vec![("Content-Type", "application/json")])).collect());
    let c = client(&url, ApiType::OpenAiChat, "gpt-5.4", Arc::new(StaticKey("sk-test".into())));
    let e = c.stream_turn(&req(), &CancelToken::new(), &mut |_| {}).unwrap_err();
    assert!(matches!(e, ModelError::BadRequest { status: 200, .. }), "the answer itself, not a retry budget: {e:?}");
    let m = e.to_string();
    assert!(m.contains("answered 200 with an error object"), "{m}");
    assert!(m.contains("model glm-9 is not available for this key"), "the server's own words: {m}");
    assert!(m.contains("instead of an event stream"), "{m}");
    assert_eq!(seen.lock().unwrap().len(), 1, "one request: the same body would come back five times");
}

#[test]
fn a_200_that_is_a_whole_non_streamed_reply_is_named_and_not_replayed() {
    let body = r#"{"choices":[{"message":{"role":"assistant","content":"مرحبا"},"finish_reason":"stop"}]}"#;
    let (url, seen) = serve((0..5).map(|_| err(200, body, vec![("Content-Type", "application/json")])).collect());
    let c = client(&url, ApiType::OpenAiChat, "gpt-5.4", Arc::new(StaticKey("sk-test".into())));
    let mut evs = vec![];
    let e = c.stream_turn(&req(), &CancelToken::new(), &mut |e| evs.push(e)).unwrap_err();
    let m = e.to_string();
    assert!(m.contains("a non-streaming chat completion"), "{m}");
    assert!(m.contains("does not replay"), "{m}");
    assert!(evs.is_empty(), "no text was invented from the body: {evs:?}");
    assert_eq!(seen.lock().unwrap().len(), 1);
}

// The other side of the same coin: a stream that opened and then ended with nothing in it is a retryable stream error,
// not a wrong-shaped 200 - the body is not JSON, so the guard leaves it alone.
#[test]
fn a_stream_that_opened_and_ended_empty_is_still_a_retryable_stream_error() {
    let (url, seen) = serve(vec![ok(": keep-alive\n\n".to_string()), ok(chat_stream("hi again"))]);
    let c = client(&url, ApiType::OpenAiChat, "gpt-5.4", Arc::new(StaticKey("sk-test".into())))
        .with_retry(RetryPolicy::default())
        .with_sleeper(Arc::new(NoSleep(Mutex::new(vec![]))));
    let r = c.stream_turn(&req(), &CancelToken::new(), &mut |_| {}).unwrap();
    assert_eq!(r.text(), "hi again");
    assert_eq!(seen.lock().unwrap().len(), 2, "the broken stream was retried, not reported as a wrong-shaped 200");
}

// Defect 2, model side: the tool-call preview must reach the core event stream. It used to stop at the models crate -
// ToolCallStart and ToolCallArgsDelta fell into the adapter's catch-all, so the engine had nothing to forward and the UI
// saw the call appear only when it was already finished.
#[test]
fn tool_input_preview_reaches_the_core_event_stream() {
    let (url, _seen) = serve(vec![ok(anthropic_stream())]);
    let dir = ProviderDirectory::fixed(
        vec![json!({"providerId":"p1","config":{"api":{"type":"anthropic-messages","baseUrl":url},"access":{"type":"api-key","apiKey":"sk"},"builtinModelIds":["GLM-5.3"]}})],
        Some(json!({"providerId":"p1","modelId":"GLM-5.3"})),
    );
    let cm = CoreModelClient::new(Arc::new(dir), None, Arc::new(UreqTransport::new()));
    let mr = ModelRequest { session_id: None, model: None, model_selection: None, thought_level: Some("high".into()), system: None,
        messages: vec![Message::user("اقرأ", None)].into(),
        tools: vec![ToolSpec { name: "read".into(), description: "d".into(), input_schema: json!({"type":"object"}) }] };
    let mut evs = vec![];
    cm.stream(&mr, &Arc::new(AtomicBool::new(false)), &mut |e| evs.push(e)).unwrap();
    let inputs: Vec<(String, Option<String>, String)> = evs.iter().filter_map(|e| match e {
        ModelEvent::ToolInput { id, name, fragment } => Some((id.clone(), name.clone(), fragment.clone())),
        _ => None,
    }).collect();
    assert_eq!(inputs.len(), 3, "open, two fragments: {inputs:?}");
    assert_eq!(inputs[0].0, "tu1");
    assert_eq!(inputs[0].1.as_deref(), Some("read"), "the opening event names the call");
    assert_eq!(inputs[0].2, "", "and carries no fragment");
    assert_eq!(inputs[1].1, None, "later events are fragments only");
    let streamed: String = inputs.iter().map(|(_, _, f)| f.as_str()).collect();
    assert_eq!(streamed, "{\"path\":\"ملف.txt\"}", "the raw argument fragments, in order");
    assert!(evs.iter().any(|e| matches!(e, ModelEvent::ToolCall(c) if c.name == "read" && c.input["path"] == "ملف.txt")));
}

// Defect 3, Anthropic half: the provider's thinking signature has to survive from the wire into stored history and
// back out again verbatim. It used to stop at the decoder - the signature was accumulated in the block and then thrown
// away with the rest of the reasoning, so every replay carried an unsigned (or no) thinking block.
#[test]
fn the_provider_signature_reaches_the_core_stream_and_is_replayed_verbatim() {
    let (url, _seen) = serve(vec![ok(anthropic_stream())]);
    let dir = ProviderDirectory::fixed(
        vec![json!({"providerId":"p1","config":{"api":{"type":"anthropic-messages","baseUrl":url},"access":{"type":"api-key","apiKey":"sk"},"builtinModelIds":["GLM-5.3"]}})],
        Some(json!({"providerId":"p1","modelId":"GLM-5.3"})),
    );
    let cm = CoreModelClient::new(Arc::new(dir), None, Arc::new(UreqTransport::new()));
    let mr = ModelRequest { session_id: None, model: None, model_selection: None, thought_level: Some("high".into()), system: None,
        messages: vec![Message::user("فكر", None)].into(),
        tools: vec![ToolSpec { name: "read".into(), description: "d".into(), input_schema: json!({"type":"object"}) }] };
    let mut evs = vec![];
    cm.stream(&mr, &Arc::new(AtomicBool::new(false)), &mut |e| evs.push(e)).unwrap();
    let sigs: Vec<String> = evs.iter().filter_map(|e| match e {
        ModelEvent::ReasoningSignature(s) => Some(s.clone()),
        _ => None,
    }).collect();
    assert_eq!(sigs, vec!["sig1".to_string()], "the provider's own signature, not a regenerated one");

    let signed = Message { id: "a".into(), role: Role::Assistant,
        parts: vec![Part::Reasoning { text: "أفكر".into(), signature: Some("sig1".into()) }, Part::Text { text: "مرحبا".into() }],
        ts: 0, turn_id: None, kind: None, keep_from: None };
    let wire = to_wire_messages(&[signed]);
    assert_eq!(wire[0]["content"][0], json!({"type":"thinking","thinking":"أفكر","signature":"sig1"}), "{wire:?}");
    assert_eq!(wire[0]["content"][1], json!({"type":"text","text":"مرحبا"}));
    let unsigned = Message { id: "b".into(), role: Role::Assistant,
        parts: vec![Part::Reasoning { text: "أفكر".into(), signature: None }, Part::Text { text: "مرحبا".into() }],
        ts: 0, turn_id: None, kind: None, keep_from: None };
    let wire2 = to_wire_messages(&[unsigned]);
    assert_eq!(wire2[0]["content"].as_array().unwrap().len(), 1, "unsigned thinking stays out: {wire2:?}");
    assert_eq!(wire2[0]["content"][0]["type"], "text");
}

// A signature with no thinking text must not invent a block either.
#[test]
fn a_signature_with_no_thinking_text_adds_nothing_to_history() {
    let only_sig = Message { id: "c".into(), role: Role::Assistant,
        parts: vec![Part::Reasoning { text: "".into(), signature: Some("sig".into()) }, Part::Text { text: "x".into() }],
        ts: 0, turn_id: None, kind: None, keep_from: None };
    let wire = to_wire_messages(&[only_sig]);
    assert_eq!(wire[0]["content"].as_array().unwrap().len(), 1, "{wire:?}");
}
