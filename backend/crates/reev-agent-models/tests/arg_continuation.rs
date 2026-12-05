//! Length-truncated tool calls: the client continues the same call once instead of letting the
//! partial buffer reach parse_args, and every failure variant names what actually happened.
use reev_agent_models::auth::StaticKey;
use reev_agent_models::client::HttpModelClient;
use reev_agent_models::rules::ModelRules;
use reev_agent_models::transport::UreqTransport;
use reev_agent_models::*;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

struct Resp { status: u16, body: String }
fn ok(body: String) -> Resp { Resp { status: 200, body } }
fn err(status: u16, body: &str) -> Resp { Resp { status, body: body.into() } }

/// Scripted local server: one response per accepted connection; records the JSON body of each request.
fn serve(resps: Vec<Resp>) -> (String, Arc<Mutex<Vec<Value>>>) {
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
            let body: Value = serde_json::from_slice(&buf[head_end..head_end + clen]).unwrap_or(Value::Null);
            s2.lock().unwrap().push(body);
            let mut out = format!("HTTP/1.1 {} X\r\nConnection: close\r\n", r.status);
            if r.status == 200 { out += "Content-Type: text/event-stream\r\n"; }
            out += "\r\n";
            c.write_all(out.as_bytes()).unwrap();
            c.write_all(r.body.as_bytes()).unwrap();
            c.flush().unwrap();
        }
    });
    (url, seen)
}

fn sse(datas: &[Value]) -> String {
    let mut out = datas.iter().map(|d| format!("data: {d}\n\n")).collect::<String>();
    out += "data: [DONE]\n\n";
    out
}

const CAP: u64 = 4096;
const PARTIAL: &str = "{\"path\":\"a.txt\",\"content\":\"hel";
const REST: &str = "lo\"}";
const FULL: &str = "{\"path\":\"a.txt\",\"content\":\"hello\"}";

fn chat_client(url: &str) -> HttpModelClient {
    let ep = ModelEndpoint { api_type: ApiType::OpenAiChat, base_url: url.into(), model_id: "GLM-4.7".into(), headers: vec![] };
    HttpModelClient::new(ep, Arc::new(StaticKey("k".into())), Arc::new(UreqTransport::new()), &ModelRules::builtin()).unwrap()
}
fn anthropic_client(url: &str) -> HttpModelClient {
    let ep = ModelEndpoint { api_type: ApiType::AnthropicMessages, base_url: url.into(), model_id: "claude-sonnet-5".into(), headers: vec![] };
    HttpModelClient::new(ep, Arc::new(StaticKey("k".into())), Arc::new(UreqTransport::new()), &ModelRules::builtin()).unwrap()
}
fn req() -> TurnRequest { req_level("enabled") }
fn req_level(level: &str) -> TurnRequest {
    let mut r = TurnRequest::new("sys", vec![json!({"role":"user","content":"write the file"})]);
    r.max_output_tokens = CAP;
    r.reasoning_level = level.into();
    r
}
struct Out { tools: Vec<Value>, starts: usize, res: Result<TurnResult, ModelError> }
fn run(c: &HttpModelClient) -> Out {
    let r = if c.build_body(&req()).is_ok() { req() } else { req_level("high") };
    let (mut tools, mut starts) = (vec![], 0usize);
    let res = c.stream_turn(&r, &CancelToken::new(), &mut |e| match e {
        StreamEvent::ToolCallDone { input, .. } => tools.push(input),
        StreamEvent::ToolCallStart { .. } => starts += 1,
        _ => {}
    });
    Out { tools, starts, res }
}

/// First response: a Write call cut mid-argument with finish_reason length.
fn truncated_first() -> Resp {
    ok(sse(&[
        json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":"Write","arguments":PARTIAL}}]},"finish_reason":null}]}),
        json!({"choices":[{"delta":{},"finish_reason":"length"}],"usage":{"prompt_tokens":100,"completion_tokens":40}}),
    ]))
}
fn continued(args: &str, finish: &str) -> Resp {
    ok(sse(&[
        json!({"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"name":"Write","arguments":args}}]},"finish_reason":null}]}),
        json!({"choices":[{"delta":{},"finish_reason":finish}],"usage":{"prompt_tokens":150,"completion_tokens":5}}),
    ]))
}

#[test]
fn truncated_call_is_continued_once_and_completes() {
    let (url, seen) = serve(vec![truncated_first(), continued(REST, "tool_calls")]);
    let o = run(&chat_client(&url));
    let r = o.res.unwrap();
    // one logical call: one ToolCallStart from the first attempt (the seeded continuation adds
    // none), one Done with the merged arguments
    assert_eq!(o.starts, 1);
    assert_eq!(o.tools, vec![json!({"path":"a.txt","content":"hello"})]);
    assert_eq!(r.stop_reason, StopReason::ToolUse);
    // usage is the SUM of both requests, not the continuation's alone
    assert_eq!((r.usage.input_tokens, r.usage.output_tokens), (250, 45), "usage {:?}", r.usage);
    // the continuation request carried the partial arguments verbatim
    let last = seen.lock().unwrap().pop().unwrap();
    let msgs = last["messages"].as_array().unwrap();
    let tail = msgs.last().unwrap();
    assert_eq!(tail["role"], "assistant");
    assert_eq!(tail["tool_calls"][0]["function"]["arguments"], PARTIAL);
}

#[test]
fn restarted_call_uses_the_continuation_only_arguments() {
    // the model re-sends the FULL arguments instead of continuing: concatenation is garbage, the
    // continuation-only tail parses and is the call
    let (url, _seen) = serve(vec![truncated_first(), continued(FULL, "tool_calls")]);
    let o = run(&chat_client(&url));
    o.res.unwrap();
    assert_eq!(o.tools, vec![json!({"path":"a.txt","content":"hello"})]);
}

#[test]
fn second_truncation_fails_naming_the_numbers() {
    let cut = &FULL[..FULL.len() - 3];
    let (url, _seen) = serve(vec![truncated_first(), continued(cut, "length")]);
    let o = run(&chat_client(&url));
    let r = o.res.unwrap();
    assert_eq!(r.stop_reason, StopReason::ToolUse);
    assert_eq!(o.tools.len(), 1);
    let msg = o.tools[0]["_arguments_error"].as_str().unwrap();
    assert!(msg.contains("still incomplete after one continuation"), "{msg}");
    assert!(msg.contains("more than 8192 tokens") && msg.contains("cap of 4096"), "{msg}");
    assert!(!msg.contains("Re-send the whole call"), "{msg}");
}

#[test]
fn rejected_continuation_reports_a_provider_limitation() {
    let (url, _seen) = serve(vec![truncated_first(), err(400, "nope")]);
    let o = run(&chat_client(&url));
    o.res.unwrap();
    assert_eq!(o.tools.len(), 1);
    let msg = o.tools[0]["_arguments_error"].as_str().unwrap();
    assert!(msg.contains("provider rejected the continuation request"), "{msg}");
    assert!(msg.contains("provider limitation, not a size limit"), "{msg}");
}

#[test]
fn mismatched_continuation_reports_a_provider_limitation() {
    let other = ok(sse(&[
        json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c2","function":{"name":"Read","arguments":"{}"}}]},"finish_reason":null}]}),
        json!({"choices":[{"delta":{},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":10,"completion_tokens":2}}),
    ]));
    let (url, seen) = serve(vec![truncated_first(), other]);
    let o = run(&chat_client(&url));
    o.res.unwrap();
    assert_eq!(o.tools.len(), 1);
    let msg = o.tools[0]["_arguments_error"].as_str().unwrap();
    assert!(msg.contains("did not continue the interrupted tool call"), "{msg}");
    assert!(msg.contains("provider limitation"), "{msg}");
}

#[test]
fn anthropic_transport_fails_naming_the_cap() {
    let frames = [
        json!({"type":"message_start","message":{"usage":{"input_tokens":50,"output_tokens":1}}}),
        json!({"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"tu1","name":"Write","input":{}}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":PARTIAL}}),
        json!({"type":"message_delta","delta":{"stop_reason":"max_tokens"},"usage":{"output_tokens":40}}),
        json!({"type":"message_stop"}),
    ];
    let body = frames.iter().map(|v| format!("data: {v}\n\n")).collect::<String>();
    let (url, _seen) = serve(vec![ok(body)]);
    let o = run(&anthropic_client(&url));
    o.res.unwrap();
    assert_eq!(o.tools.len(), 1);
    let msg = o.tools[0]["_arguments_error"].as_str().unwrap();
    assert!(msg.contains("cannot continue an interrupted tool call"), "{msg}");
    assert!(msg.contains("cap of 4096 tokens"), "{msg}");
    assert!(!msg.contains("Re-send the whole call"), "{msg}");
}

#[test]
fn malformed_json_at_a_normal_stop_still_fails_safe() {
    // genuine garbage (stop is NOT length): the old error path is untouched
    let bad = ok(sse(&[
        json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":"Write","arguments":"{\"path\":"}}]},"finish_reason":null}]}),
        json!({"choices":[{"delta":{},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":10,"completion_tokens":3}}),
    ]));
    let (url, _seen) = serve(vec![bad]);
    let o = run(&chat_client(&url));
    o.res.unwrap();
    assert_eq!(o.tools.len(), 1);
    let msg = o.tools[0]["_arguments_error"].as_str().unwrap();
    assert!(msg.contains("not valid JSON"), "{msg}");
}
