use reev_agent_models::auth::StaticKey;
use reev_agent_models::client::HttpModelClient;


use reev_agent_models::rules::ModelRules;
use reev_agent_models::transport::UreqTransport;
use reev_agent_models::*;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

#[allow(dead_code)]
struct Resp { status: u16, headers: Vec<(&'static str, &'static str)>, body: String, piece: usize }
fn ok(body: String) -> Resp { Resp { status: 200, headers: vec![("Content-Type", "text/event-stream")], body, piece: 7 } }
#[allow(dead_code)]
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

const AR: &str = "مرحباً يا أحمد 👋 هقرا الملف";
const THINK: &str = "أفكر في الطلب";
const PATH_JSON: &str = "{\"path\":\"/ملفات/ا.txt\",\"note\":\"\\u0645\\u0631\"}"; // escapes stay escaped on the wire
fn want_tool() -> Value { json!({"path":"/ملفات/ا.txt","note":"مر"}) }

/// One wire frame: optional `event:` name and the data payload.
type Frame = (Option<&'static str>, String);
fn f(e: &'static str, d: Value) -> Frame { (Some(e), d.to_string()) }
fn d(d: Value) -> Frame { (None, d.to_string()) }
/// Render frames with the given line ending, optionally with keepalive comments / pings between frames.
fn render(frames: &[Frame], eol: &str, keepalive: bool) -> String {
    let mut out = String::new();
    for (i, (e, data)) in frames.iter().enumerate() {
        if keepalive && i % 2 == 0 { out += &format!(": keepalive{eol}{eol}"); }
        if let Some(e) = e { out += &format!("event: {e}{eol}"); }
        out += &format!("data: {data}{eol}{eol}");
    }
    out
}
/// Split a JSON string literal's payload into fragments, cutting inside the `\u0645` escape and inside Arabic text.
fn fragments(json_text: &str) -> Vec<String> {
    let cut1 = json_text.find("\\u0645").unwrap() + 3; // inside the first escape: `\u0`
    let cut2 = json_text.find("ملفات").unwrap() + "مل".len() + 1; // in the middle of a 2-byte letter boundary is not valid str; use char boundary
    let cut2 = (cut2..).find(|i| json_text.is_char_boundary(*i)).unwrap();
    let (a, b) = (cut1.min(cut2), cut1.max(cut2));
    vec![json_text[..a].into(), json_text[a..b].into(), json_text[b..].into()]
}

struct Target { label: &'static str, api: ApiType, model: &'static str, url: &'static str, frames: fn(Variant) -> Vec<Frame> }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Variant { Plain, UsageLast, DoneTwice }

fn anthropic_frames(v: Variant) -> Vec<Frame> {
    let fr = fragments(PATH_JSON);
    let start_usage = if v == Variant::UsageLast { json!({"input_tokens":0,"output_tokens":0}) } else { json!({"input_tokens":120,"cache_read_input_tokens":80,"output_tokens":1}) };
    let end_usage = if v == Variant::UsageLast { json!({"input_tokens":120,"cache_read_input_tokens":80,"output_tokens":42}) } else { json!({"output_tokens":42}) };
    let mut out = vec![
        f("message_start", json!({"type":"message_start","message":{"usage":start_usage}})),
        f("ping", json!({"type":"ping"})),
        f("content_block_start", json!({"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":""}})),
        f("content_block_delta", json!({"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":THINK}})),
        f("content_block_delta", json!({"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"sig"}})),
        f("content_block_stop", json!({"type":"content_block_stop","index":0})),
        f("content_block_start", json!({"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}})),
        f("content_block_delta", json!({"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":AR}})),
        f("content_block_stop", json!({"type":"content_block_stop","index":1})),
        f("content_block_start", json!({"type":"content_block_start","index":2,"content_block":{"type":"tool_use","id":"tu1","name":"read","input":{}}})),
    ];
    for x in fr { out.push(f("content_block_delta", json!({"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":x}}))); }
    out.push(f("content_block_stop", json!({"type":"content_block_stop","index":2})));
    out.push(f("message_delta", json!({"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":end_usage})));
    out.push(f("message_stop", json!({"type":"message_stop"})));
    out
}
fn chat_frames(v: Variant) -> Vec<Frame> {
    let fr = fragments(PATH_JSON);
    let ch = |delta: Value, fin: Option<&str>| d(json!({"id":"c","choices":[{"index":0,"delta":delta,"finish_reason":fin}]}));
    let usage = json!({"prompt_tokens":120,"completion_tokens":42,"prompt_tokens_details":{"cached_tokens":80}});
    let mut out = vec![
        ch(json!({"role":"assistant","reasoning_content":THINK}), None),
        ch(json!({"content":AR}), None),
        ch(json!({"tool_calls":[{"index":0,"id":"c1","type":"function","function":{"name":"read","arguments":fr[0]}}]}), None),
        ch(json!({"tool_calls":[{"index":0,"function":{"arguments":fr[1]}}]}), None),
        ch(json!({"tool_calls":[{"index":0,"function":{"arguments":fr[2]}}]}), None),
    ];
    match v {
        // GLM style: usage rides on the finish chunk
        Variant::Plain => out.push(d(json!({"id":"c","choices":[{"index":0,"delta":{},"finish_reason":"tool_calls"}],"usage":usage}))),
        // OpenAI include_usage style: finish chunk, then a usage-only chunk with empty choices
        _ => { out.push(ch(json!({}), Some("tool_calls"))); out.push(d(json!({"id":"c","choices":[],"usage":usage}))); }
    }
    out.push((None, "[DONE]".into()));
    if v == Variant::DoneTwice { out.push((None, "[DONE]".into())); out.push((None, "[DONE]".into())); }
    out
}
fn responses_frames(_v: Variant) -> Vec<Frame> {
    let fr = fragments(PATH_JSON);
    let mut out = vec![
        f("response.reasoning_summary_text.delta", json!({"type":"response.reasoning_summary_text.delta","delta":THINK})),
        f("response.output_text.delta", json!({"type":"response.output_text.delta","item_id":"m","output_index":1,"delta":AR})),
        f("response.output_item.added", json!({"type":"response.output_item.added","output_index":2,"item":{"type":"function_call","id":"f1","call_id":"c1","name":"read","arguments":""}})),
    ];
    for x in fr { out.push(f("response.function_call_arguments.delta", json!({"type":"response.function_call_arguments.delta","item_id":"f1","output_index":2,"delta":x}))); }
    out.push(f("response.output_item.done", json!({"type":"response.output_item.done","output_index":2,"item":{"type":"function_call","id":"f1","call_id":"c1","name":"read","arguments":PATH_JSON}})));
    out.push(f("response.completed", json!({"type":"response.completed","response":{"status":"completed","usage":{"input_tokens":120,"output_tokens":42,"input_tokens_details":{"cached_tokens":80}}}})));
    out
}

fn targets() -> Vec<Target> {
    vec![
        Target { label: "GLM anthropic-compat", api: ApiType::AnthropicMessages, model: "GLM-5.3", url: "", frames: anthropic_frames },
        Target { label: "Anthropic", api: ApiType::AnthropicMessages, model: "claude-sonnet-5", url: "", frames: anthropic_frames },
        Target { label: "GLM openai-compat", api: ApiType::OpenAiChat, model: "GLM-4.7", url: "", frames: chat_frames },
        Target { label: "OpenAI-compat chat", api: ApiType::OpenAiChat, model: "meta/llama-3.1-70b-instruct", url: "", frames: chat_frames },
        Target { label: "OpenAI responses", api: ApiType::OpenAiResponses, model: "gpt-5.4", url: "", frames: responses_frames },
    ]
}
fn client(url: &str, t: &Target) -> HttpModelClient {
    let ep = ModelEndpoint { api_type: t.api, base_url: url.into(), model_id: t.model.into(), headers: vec![] };
    HttpModelClient::new(ep, Arc::new(StaticKey("k".into())), Arc::new(UreqTransport::new()), &ModelRules::builtin()).unwrap()
}
fn req(c: &HttpModelClient) -> TurnRequest {
    let mut r = TurnRequest::new("sys", vec![json!({"role":"user","content":"اقرأ الملف"})]);
    let lv = ModelProvider::model_info(c).reasoning_levels;
    r.reasoning_level = ["enabled", "high"].iter().find(|x| lv.iter().any(|l| l == **x)).map(|x| x.to_string()).or_else(|| lv.first().cloned()).unwrap_or_else(|| "enabled".into());
    r.max_output_tokens = 2048;
    r
}
struct Out { text: String, thinking: String, tools: Vec<Value>, res: Result<TurnResult, ModelError> }
fn run(c: &HttpModelClient) -> Out {
    let (mut text, mut thinking, mut tools) = (String::new(), String::new(), vec![]);
    let res = c.stream_turn(&req(c), &CancelToken::new(), &mut |e| match e {
        StreamEvent::TextDelta(t) => text += &t,
        StreamEvent::ThinkingDelta(t) => thinking += &t,
        StreamEvent::ToolCallDone { input, .. } => tools.push(input),
        _ => {}
    });
    Out { text, thinking, tools, res }
}
fn check_full(label: &str, api: ApiType, ctx: &str, o: &Out) {
    let r = o.res.as_ref().unwrap_or_else(|e| panic!("{label} {ctx}: {e}"));
    assert_eq!(o.text, AR, "{label} {ctx}");
    assert_eq!(o.thinking, THINK, "{label} {ctx}");
    assert_eq!(o.tools, vec![want_tool()], "{label} {ctx}");
    assert_eq!(r.stop_reason, StopReason::ToolUse, "{label} {ctx}");
    // Anthropic reports uncached input separately; OpenAI-style prompt_tokens include the cached part (input_tokens is uncached).
    let uncached = if api == ApiType::AnthropicMessages { 120 } else { 40 };
    assert_eq!((r.usage.input_tokens, r.usage.cache_read_tokens, r.usage.output_tokens), (uncached, 80, 42), "{label} {ctx}: usage {:?}", r.usage);
}

#[test]
fn every_provider_stream_survives_line_endings_keepalives_and_network_chunking() {
    for t in targets() {
        let mut combos = vec![];
        for eol in ["\n", "\r\n", "\r"] { for piece in [1usize, 3, 7, 4096] { for ka in [false, true] { combos.push((eol, piece, ka)); } } }
        let variants: &[Variant] = if t.api == ApiType::OpenAiChat { &[Variant::Plain, Variant::UsageLast] } else { &[Variant::Plain, Variant::UsageLast] };
        for v in variants {
            let resps: Vec<Resp> = combos.iter().map(|(eol, piece, ka)| Resp { status: 200, headers: vec![("Content-Type", "text/event-stream")], body: render(&(t.frames)(*v), eol, *ka), piece: *piece }).collect();
            let (url, seen) = serve(resps);
            let c = client(&url, &t);
            for (eol, piece, ka) in &combos {
                let o = run(&c);
                check_full(t.label, t.api, &format!("{v:?} eol={eol:?} piece={piece} keepalive={ka}"), &o);
            }
            assert_eq!(seen.lock().unwrap().len(), combos.len(), "{}: no retries expected", t.label);
        }
    }
}

#[test]
fn duplicate_done_markers_and_trailing_junk_after_the_end_are_ignored() {
    let t = &targets()[2];
    let mut body = render(&chat_frames(Variant::DoneTwice), "\n", false);
    body += "data: {\"choices\":[{\"delta\":{\"content\":\"late junk\"}}]}\n\n: trailing comment\n\n";
    let (url, _) = serve(vec![ok(body)]);
    let o = run(&client(&url, t));
    let r = o.res.unwrap();
    assert_eq!(o.text, AR, "content after [DONE] is not shown");
    assert_eq!(r.stop_reason, StopReason::ToolUse);
    assert_eq!(o.tools, vec![want_tool()], "the call is delivered exactly once");
}

#[test]
fn a_cut_stream_after_the_first_token_is_retried_and_continued_not_restarted() {
    // A transport drop after the first token used to end the turn with zero retries while the
    // policy allows eleven, and the reference continues the cut answer instead of starting it
    // over. Both halves are asserted here: the retry happens (two requests), and the answer the
    // user already saw is not shown a second time.
    for t in targets() {
        let full = render(&(t.frames)(Variant::Plain), "\n", false);
        // cut right after the text has streamed (before the tool call is announced)
        let cut = full.find("tu1").or_else(|| full.find("\"id\":\"c1\"")).or_else(|| full.find("\"call_id\":\"c1\"")).unwrap();
        let (url, seen) = serve(vec![ok(full[..cut].to_string()), ok(full.clone())]);
        let c = client(&url, &t).with_sleeper(Arc::new(NoSleep));
        let o = run(&c);
        assert_eq!(seen.lock().unwrap().len(), 2, "{}: a cut stream is retried instead of failing on the first attempt", t.label);
        check_full(t.label, t.api, "after a cut stream", &o);
        assert_eq!(o.text, AR, "{}: the answer is continued, not shown twice", t.label);
        assert_eq!(o.tools, vec![want_tool()], "{}: the call is delivered exactly once", t.label);
    }
}

#[test]
fn a_cut_stream_that_already_announced_a_tool_call_is_not_retried() {
    // The boundary of the resume above: once a tool call is on the wire, a replay could run it
    // twice, so the cut stays a clean stream error instead of a retry.
    for t in targets() {
        let full = render(&(t.frames)(Variant::Plain), "\n", false);
        let start = ["\"tool_calls\"", "\"tool_use\"", "\"function_call\""].iter().find_map(|m| full.find(m)).unwrap();
        let cut = start + full[start..].find("\n\n").unwrap() + 2;
        let (url, seen) = serve(vec![ok(full[..cut].to_string()), ok(full.clone())]);
        let c = client(&url, &t).with_sleeper(Arc::new(NoSleep));
        let o = run(&c);
        assert_eq!(seen.lock().unwrap().len(), 1, "{}: a replay could run the tool twice", t.label);
        assert!(matches!(o.res, Err(ModelError::Stream(_))), "{}: {:?}", t.label, o.res.as_ref().err());
        assert_eq!(o.text, AR, "{}: text shown once", t.label);
        assert!(o.tools.is_empty(), "{}", t.label);
    }
}

#[test]
fn empty_body_and_headers_only_are_retryable_network_class_errors() {
    for t in targets() {
        let (url, seen) = serve(vec![ok(String::new()), ok(render(&(t.frames)(Variant::Plain), "\n", false))]);
        let sl = client(&url, &t).with_sleeper(Arc::new(NoSleep));
        let o = run(&sl);
        // nothing was delivered, so the client retries transparently and the second response completes the turn
        check_full(t.label, t.api, "after empty first response", &o);
        assert_eq!(seen.lock().unwrap().len(), 2, "{}", t.label);
    }
}
struct NoSleep;
impl reev_agent_models::retry::Sleeper for NoSleep { fn sleep(&self, _: std::time::Duration, _: &CancelToken) -> bool { true } }

#[test]
fn truncated_sse_stream_still_counts_as_received() {
    // Server closes the connection before any finish/[DONE] frame: the client must
    // keep draining (client.rs: the post_stream sink returns true whether or not the
    // stream was complete), emit the partial deltas it received, and only then
    // surface the truncation as a Stream error from dec.finish() - so a failover
    // layer can retry while no content was lost silently.
    let t = Target { label: "OpenAI-compat chat", api: ApiType::OpenAiChat, model: "meta/llama-3.1-70b-instruct", url: "", frames: chat_frames };
    let frames = vec![
        (None, json!({"id":"c","choices":[{"index":0,"delta":{"role":"assistant","content":"مرحباً"},"finish_reason":null}]}).to_string()),
    ];
    let (url, _seen) = serve(vec![ok(render(&frames, "\n", false))]);
    // One attempt on purpose: this test is about what a truncated body delivers before it fails,
    // not about the retry policy that now continues such a stream.
    let c = client(&url, &t).with_retry(reev_agent_models::retry::RetryPolicy::none());
    let out = run(&c);
    assert_eq!(out.text, "مرحباً", "partial deltas must be emitted before the error");
    match out.res {
        Err(ModelError::Stream(m)) => assert!(m.contains("finish_reason"), "unexpected error: {m}"),
        other => panic!("truncated stream must surface a Stream error, got: {other:?}"),
    }
}
