//! What one reply actually sends, byte by byte, on the main chat path (Anthropic-shaped SSE over loopback, the shape
//! the engine uses for every non-Live provider). Measurement only: nothing here changes behaviour.
//!
//! The questions this answers, each from a run rather than from reading code:
//! - per step, how much of the body is system prompt, tool definitions, and messages, and how much of the body is
//!   byte-identical to the previous step's body (the part a prompt cache could reuse);
//! - what the tool definitions cost, in bytes and in the tree's own token estimate (`usage.rs`: bytes/4);
//! - whether any prompt-cache marker reaches the wire with the standard policy applied;
//! - whether the usage events carry the provider's cache numbers through to the caller;
//! - whether the model layer trims history at all, or sends every message it was handed.
use reev_agent_models::auth::StaticKey;
use reev_agent_models::cache_policy::{count_breakpoints, CachePolicy};
use reev_agent_models::client::HttpModelClient;
use reev_agent_models::retry::RetryPolicy;
use reev_agent_models::rules::ModelRules;
use reev_agent_models::transport::UreqTransport;
use reev_agent_models::*;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const TOOL_CALLS: usize = 3;
const THINK_MS: u64 = 100;
const TOOLS: usize = 38;
const LARGE_HISTORY_BYTES: usize = 200 * 1024;

#[derive(Clone, Default)]
struct Seen {
    connections: usize,
    bodies: Vec<Vec<u8>>,
    down_bytes: usize,
}

fn serve() -> (String, Arc<Mutex<Seen>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Seen::default()));
    let s2 = seen.clone();
    std::thread::spawn(move || {
        for conn in l.incoming() {
            let Ok(conn) = conn else { return };
            s2.lock().unwrap().connections += 1;
            handle(conn, s2.clone());
        }
    });
    (url, seen)
}

fn handle(mut c: TcpStream, seen: Arc<Mutex<Seen>>) {
    let mut buf: Vec<u8> = vec![];
    loop {
        let head_end = loop {
            if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") { break p + 4; }
            let mut tmp = [0u8; 8192];
            match c.read(&mut tmp) {
                Ok(0) | Err(_) => return,
                Ok(n) => buf.extend_from_slice(&tmp[..n]),
            }
        };
        let head = String::from_utf8_lossy(&buf[..head_end]).to_lowercase();
        let clen = head.lines().find_map(|l| l.strip_prefix("content-length: ")).and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(0);
        while buf.len() < head_end + clen {
            let mut tmp = [0u8; 8192];
            match c.read(&mut tmp) {
                Ok(0) | Err(_) => return,
                Ok(n) => buf.extend_from_slice(&tmp[..n]),
            }
        }
        let body: Vec<u8> = buf[head_end..head_end + clen].to_vec();
        let step = {
            let mut g = seen.lock().unwrap();
            g.bodies.push(body);
            g.bodies.len() - 1
        };
        buf.drain(..head_end + clen);
        let out = if step >= TOOL_CALLS { text_step() } else { tool_step(step) };
        std::thread::sleep(Duration::from_millis(THINK_MS));
        let head_out = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\nCache-Control: no-cache\r\n\r\n";
        if c.write_all(head_out.as_bytes()).is_err() { return; }
        let mut down = 0usize;
        for piece in out.as_bytes().chunks(7) {
            let mut frame = format!("{:x}\r\n", piece.len()).into_bytes();
            frame.extend_from_slice(piece);
            frame.extend_from_slice(b"\r\n");
            down += frame.len();
            if c.write_all(&frame).is_err() || c.flush().is_err() { return; }
        }
        if c.write_all(b"0\r\n\r\n").is_err() { return; }
        seen.lock().unwrap().down_bytes += down;
    }
}

fn sse(events: &[(&str, Value)]) -> String {
    events.iter().map(|(e, d)| format!("event: {e}\ndata: {d}\n\n")).collect()
}

/// A tool-use step whose usage line reports what a provider reports on a cache hit and a cache write, so the caller's
/// view of the cache can be read off the same run.
fn tool_step(i: usize) -> String {
    sse(&[
        ("message_start", json!({"type":"message_start","message":{"usage":{"input_tokens":10,"output_tokens":1,
            "cache_read_input_tokens":2048,"cache_creation_input_tokens":512}}})),
        ("content_block_start", json!({"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":format!("tu{i}"),"name":"Read","input":{}}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"path\":\"f.txt\"}"}})),
        ("content_block_stop", json!({"type":"content_block_stop","index":0})),
        ("message_delta", json!({"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":2}})),
        ("message_stop", json!({"type":"message_stop"})),
    ])
}

fn text_step() -> String {
    sse(&[
        ("message_start", json!({"type":"message_start","message":{"usage":{"input_tokens":10,"output_tokens":1}}})),
        ("content_block_start", json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"done"}})),
        ("content_block_stop", json!({"type":"content_block_stop","index":0})),
        ("message_delta", json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":1}})),
        ("message_stop", json!({"type":"message_stop"})),
    ])
}

fn client(transport: &Arc<UreqTransport>, url: &str, cache: bool) -> HttpModelClient {
    let ep = ModelEndpoint { api_type: ApiType::AnthropicMessages, base_url: url.into(), model_id: "GLM-5.3".into(), headers: vec![] };
    let c = HttpModelClient::new(ep, Arc::new(StaticKey("sk".into())), transport.clone(), &ModelRules::builtin())
        .unwrap()
        .with_retry(RetryPolicy { max_attempts: 1, ..Default::default() });
    if cache { c.with_cache_policy(CachePolicy::standard(), Some("session-1".into())) } else { c }
}

/// 38 tool definitions shaped like the agent's own: name, one-line description, a small JSON schema.
fn realistic_tools(n: usize) -> Vec<Value> {
    let names = [
        "Read", "Write", "Edit", "Bash", "Glob", "Grep", "List", "WebFetch", "WebSearch", "TodoWrite", "Task", "NotebookEdit",
        "Move", "Copy", "Delete", "Stat", "Chmod", "Diff", "ApplyPatch", "GitStatus", "GitDiff", "GitLog", "GitCommit", "GitCheckout",
        "NpmInstall", "NpmRun", "CargoCheck", "CargoTest", "PythonRun", "SqlQuery", "HttpRequest", "BrowserOpen", "Screenshot", "Clipboard",
        "EnvGet", "ProcessList", "PortCheck", "Archive",
    ];
    (0..n)
        .map(|i| {
            let name = names[i % names.len()];
            json!({
                "name": name,
                "description": format!("{name}: operates on the workspace. Reads or changes state and reports what changed. \
                    Use it when the task needs {name} and the inputs are known; it refuses unsafe paths and reports errors as text."),
                "input_schema": {"type":"object","properties":{
                    "path":{"type":"string","description":"Absolute path inside the workspace."},
                    "content":{"type":"string","description":"Content to write, when the tool takes one."},
                    "timeoutMs":{"type":"integer","description":"Upper bound on how long the tool may run."}},
                    "required":["path"]}
            })
        })
        .collect()
}

fn body_sizes(raw: &[u8]) -> (usize, usize, usize, usize, usize) {
    let v: Value = serde_json::from_slice(raw).unwrap_or(Value::Null);
    let bytes = |x: &Value| serde_json::to_vec(x).map(|b| b.len()).unwrap_or(0);
    (raw.len(), bytes(&v["system"]), bytes(&v["tools"]), bytes(&v["messages"]), count_breakpoints(&v))
}

fn common_prefix(a: &[u8], b: &[u8]) -> usize {
    let n = a.len().min(b.len());
    let mut i = 0;
    while i < n && a[i] == b[i] { i += 1; }
    i
}

fn filler(bytes: usize) -> String {
    let mut s = String::with_capacity(bytes + 256);
    let mut i = 0usize;
    while s.len() < bytes {
        s.push_str(&format!(
            "fn handler_{i}(input: &Input) -> Result<Output> {{ let v = input.field_{i}?; Ok(Output {{ id: v.id, name: \"item_{i}\", tags: vec![{}] }}) }}\n",
            i % 97
        ));
        i += 1;
    }
    s
}

/// A full reply: `TOOL_CALLS` tool calls, then a text answer. The server records each step's body.
fn reply(transport: &Arc<UreqTransport>, url: &str, history_bytes: usize, tools: &[Value], cache: bool) {
    let mut messages = vec![json!({"role":"user","content":[{"type":"text","text":filler(history_bytes)}]})];
    for step_i in 0..=TOOL_CALLS {
        let c = client(transport, url, cache);
        let mut req = TurnRequest::new("sys", messages.clone());
        req.tools = tools.to_vec();
        req.reasoning_level = "high".into();
        let r = c.stream_turn(&req, &CancelToken::new(), &mut |_| {}).unwrap();
        if step_i < TOOL_CALLS {
            assert_eq!(r.stop_reason, StopReason::ToolUse);
            let id = r.tool_calls()[0]["id"].as_str().unwrap().to_string();
            messages.push(r.as_message());
            messages.push(json!({"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":"file body"}]}));
        } else {
            assert_eq!(r.text(), "done");
        }
    }
}

fn serve_registered() -> (String, Arc<Mutex<Seen>>) { serve() }

/// The reply the engine actually sends, step by step: how much is system, tools, messages, and how much of each body is
/// byte-identical to the one before it.
#[test]
fn what_one_reply_sends_per_step() {
    let (url, seen) = serve_registered();
    let transport = Arc::new(UreqTransport::new());
    let tools = realistic_tools(TOOLS);
    reply(&transport, &url, LARGE_HISTORY_BYTES, &tools, true);
    let s = seen.lock().unwrap().clone();
    assert_eq!(s.connections, 1, "one connection for the whole reply");
    assert_eq!(s.bodies.len(), TOOL_CALLS + 1, "one request per step");
    let mut rows = vec![];
    for (i, b) in s.bodies.iter().enumerate() {
        let (total, system, tools_b, msgs, cc) = body_sizes(b);
        let shared = if i == 0 { 0 } else { common_prefix(&s.bodies[i - 1], b) };
        rows.push(format!(
            "step{i}:{{body={total},system={system},tools={tools_b},messages={msgs},shared_prefix_with_prev={shared},cache_markers={cc}}}"
        ));
    }
    println!("REQUEST_COST_STEPS tool_calls={TOOL_CALLS} tools={TOOLS} history_bytes={LARGE_HISTORY_BYTES} {}", rows.join(" "));
    assert!(s.bodies.windows(2).all(|w| w[1].len() > w[0].len()), "every step re-sends a larger body");
}

/// What the 38 tool definitions cost, and what share of the first body they are.
#[test]
fn tool_definitions_cost() {
    let (url, seen) = serve_registered();
    let transport = Arc::new(UreqTransport::new());
    let tools = realistic_tools(TOOLS);
    reply(&transport, &url, 0, &tools, true);
    let s = seen.lock().unwrap().clone();
    let first = &s.bodies[0];
    let (total, system, tools_b, msgs, _) = body_sizes(first);
    let est = |n: usize| (n + 3) / 4;
    println!(
        "REQUEST_COST_TOOLS tools={TOOLS} tools_bytes={tools_b} tools_tokens_est={} system_bytes={system} system_tokens_est={} first_body_bytes={total} messages_bytes={msgs} tools_share_pct={}",
        est(tools_b), est(system), (tools_b * 100) / total
    );
}

/// Does any prompt-cache marker reach the wire with the standard policy applied, and is the cacheable prefix stable?
#[test]
fn cache_markers_and_prefix_stability() {
    let (url, seen) = serve_registered();
    let transport = Arc::new(UreqTransport::new());
    let tools = realistic_tools(TOOLS);
    reply(&transport, &url, LARGE_HISTORY_BYTES, &tools, true);
    let s = seen.lock().unwrap().clone();
    let markers: Vec<usize> = s.bodies.iter().map(|b| body_sizes(b).4).collect();
    let raw_has_marker = s.bodies.iter().any(|b| String::from_utf8_lossy(b).contains("cache_control"));
    let prefixes: Vec<usize> = s.bodies.windows(2).map(|w| common_prefix(&w[0], &w[1])).collect();
    println!(
        "REQUEST_COST_CACHE markers_per_step={markers:?} cache_control_on_wire={raw_has_marker} shared_prefix_bytes={prefixes:?} first_body_bytes={}",
        s.bodies[0].len()
    );
}

/// The provider's cache numbers, as the caller sees them after a step that reports a cache read and a cache write.
#[test]
fn usage_cache_numbers_reach_the_caller() {
    let (url, _seen) = serve_registered();
    let transport = Arc::new(UreqTransport::new());
    let c = client(&transport, &url, true);
    let mut req = TurnRequest::new("sys", vec![json!({"role":"user","content":[{"type":"text","text":"hi"}]})]);
    req.tools = realistic_tools(2);
    req.reasoning_level = "high".into();
    let mut usage = Usage { input_tokens: 0, output_tokens: 0, cache_read_tokens: 0, cache_creation_tokens: 0 };
    let r = c.stream_turn(&req, &CancelToken::new(), &mut |e| {
        if let StreamEvent::Usage(u) = e {
            usage.input_tokens = usage.input_tokens.max(u.input_tokens);
            usage.output_tokens = usage.output_tokens.max(u.output_tokens);
            usage.cache_read_tokens = usage.cache_read_tokens.max(u.cache_read_tokens);
            usage.cache_creation_tokens = usage.cache_creation_tokens.max(u.cache_creation_tokens);
        }
    }).unwrap();
    assert_eq!(r.stop_reason, StopReason::ToolUse);
    println!(
        "REQUEST_COST_USAGE input_tokens={} cache_read_tokens={} cache_creation_tokens={} prompt_total={}",
        usage.input_tokens, usage.cache_read_tokens, usage.cache_creation_tokens, usage.prompt_total()
    );
    assert_eq!(usage.cache_read_tokens, 2048, "the provider's cache read reaches the caller");
    assert_eq!(usage.cache_creation_tokens, 512, "and the cache write");
}

/// Does the model layer trim history? It is handed 200 messages and the wire body is inspected for how many it kept.
#[test]
fn history_is_sent_whole_by_the_model_layer() {
    let (url, seen) = serve_registered();
    let transport = Arc::new(UreqTransport::new());
    let mut messages = vec![];
    for i in 0..200 {
        messages.push(json!({"role":"user","content":[{"type":"text","text":format!("message {i} {}", filler(400))}]}));
        messages.push(json!({"role":"assistant","content":[{"type":"text","text":format!("answer {i}")}]}));
    }
    let n_in = messages.len();
    let c = client(&transport, &url, true);
    let mut req = TurnRequest::new("sys", messages);
    req.tools = realistic_tools(4);
    req.reasoning_level = "high".into();
    let _ = c.stream_turn(&req, &CancelToken::new(), &mut |_| {}).unwrap();
    let s = seen.lock().unwrap().clone();
    let body: Value = serde_json::from_slice(&s.bodies[0]).unwrap();
    let n_out = body["messages"].as_array().map(|a| a.len()).unwrap_or(0);
    let bytes = s.bodies[0].len();
    println!("REQUEST_COST_HISTORY messages_in={n_in} messages_on_wire={n_out} body_bytes={bytes} trimmed={}", n_in != n_out);
    assert_eq!(n_in, n_out, "the model layer sends every message it is handed");
}
/// A realistic session: a 4 KB system prompt and a dynamic-state block that changes on every step (clock, cwd, todos).
/// The question is whether the cacheable prefix survives a state block that moves, because a breakpoint that never
/// hits costs a cache write on every step.
#[test]
fn cacheable_prefix_with_a_changing_state_block() {
    let (url, seen) = serve();
    let transport = Arc::new(UreqTransport::new());
    let system = filler(4096);
    let mut messages = vec![json!({"role":"user","content":[{"type":"text","text":filler(20 * 1024)}]})];
    let tools = realistic_tools(TOOLS);
    for step_i in 0..=TOOL_CALLS {
        let c = client(&transport, &url, true);
        let mut req = TurnRequest::new(&system, messages.clone());
        req.tools = tools.clone();
        req.reasoning_level = "high".into();
        req.dynamic_state = format!("clock=22:0{step_i} cwd=/work todos=2");
        let r = c.stream_turn(&req, &CancelToken::new(), &mut |_| {}).unwrap();
        if step_i < TOOL_CALLS {
            let id = r.tool_calls()[0]["id"].as_str().unwrap().to_string();
            messages.push(r.as_message());
            messages.push(json!({"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":"file body"}]}));
        }
    }
    let s = seen.lock().unwrap().clone();
    let sizes: Vec<usize> = s.bodies.iter().map(|b| b.len()).collect();
    let prefixes: Vec<usize> = s.bodies.windows(2).map(|w| common_prefix(&w[0], &w[1])).collect();
    let markers: Vec<usize> = s.bodies.iter().map(|b| body_sizes(b).4).collect();
    println!(
        "REQUEST_COST_STATE body_bytes={sizes:?} shared_prefix_bytes={prefixes:?} markers={markers:?} system_bytes={} tools_bytes={}",
        body_sizes(&s.bodies[0]).1, body_sizes(&s.bodies[0]).2
    );
}
/// The counterfactual to the byte-identical-tools test: one tool is added mid-reply, at step 2. The tools block sits
/// early in the body (system, then tools, then messages), so this measures how much of the cacheable prefix survives a
/// single added definition.
#[test]
fn one_new_tool_mid_reply_breaks_the_prefix_where() {
    let (url, seen) = serve();
    let transport = Arc::new(UreqTransport::new());
    let mut tools = realistic_tools(TOOLS);
    let mut messages = vec![json!({"role":"user","content":[{"type":"text","text":filler(LARGE_HISTORY_BYTES)}]})];
    for step_i in 0..=TOOL_CALLS {
        if step_i == 2 { tools.push(realistic_tools(TOOLS + 1).pop().unwrap()); }
        let c = client(&transport, &url, true);
        let mut req = TurnRequest::new("sys", messages.clone());
        req.tools = tools.clone();
        req.reasoning_level = "high".into();
        let r = c.stream_turn(&req, &CancelToken::new(), &mut |_| {}).unwrap();
        if step_i < TOOL_CALLS {
            let id = r.tool_calls()[0]["id"].as_str().unwrap().to_string();
            messages.push(r.as_message());
            messages.push(json!({"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":"file body"}]}));
        }
    }
    let s = seen.lock().unwrap().clone();
    let sizes: Vec<usize> = s.bodies.iter().map(|b| b.len()).collect();
    let prefixes: Vec<usize> = s.bodies.windows(2).map(|w| common_prefix(&w[0], &w[1])).collect();
    println!(
        "REQUEST_COST_TOOLS_CHANGE added_tool_at_step=2 body_bytes={sizes:?} shared_prefix_bytes={prefixes:?} system_bytes={}",
        body_sizes(&s.bodies[0]).1
    );
}
/// Same as above, but the added tool's name sorts last, so it lands at the end of the alphabetised tools array. The two
/// together show whether insertion position or the mere change of the tool set is what costs the prefix.
#[test]
fn a_tool_that_sorts_last_costs_less_of_the_prefix() {
    let (url, seen) = serve();
    let transport = Arc::new(UreqTransport::new());
    let mut tools = realistic_tools(TOOLS);
    let mut messages = vec![json!({"role":"user","content":[{"type":"text","text":filler(LARGE_HISTORY_BYTES)}]})];
    for step_i in 0..=TOOL_CALLS {
        if step_i == 2 {
            let mut t = realistic_tools(1).pop().unwrap();
            t["name"] = json!("ZzzTool");
            tools.push(t);
        }
        let c = client(&transport, &url, true);
        let mut req = TurnRequest::new("sys", messages.clone());
        req.tools = tools.clone();
        req.reasoning_level = "high".into();
        let r = c.stream_turn(&req, &CancelToken::new(), &mut |_| {}).unwrap();
        if step_i < TOOL_CALLS {
            let id = r.tool_calls()[0]["id"].as_str().unwrap().to_string();
            messages.push(r.as_message());
            messages.push(json!({"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":"file body"}]}));
        }
    }
    let s = seen.lock().unwrap().clone();
    let sizes: Vec<usize> = s.bodies.iter().map(|b| b.len()).collect();
    let prefixes: Vec<usize> = s.bodies.windows(2).map(|w| common_prefix(&w[0], &w[1])).collect();
    println!("REQUEST_COST_TOOLS_LAST added_tool_sorts_last body_bytes={sizes:?} shared_prefix_bytes={prefixes:?}");
}
/// Invariant 1: within a session the tools block is byte-identical between steps. That is what makes the cache hit at
/// all, and one timestamp or session id inside a description ends it silently - everything still works, just slower and
/// more expensive.
#[test]
fn the_tools_block_is_byte_identical_between_steps() {
    let (url, seen) = serve();
    let transport = Arc::new(UreqTransport::new());
    let tools = realistic_tools(TOOLS);
    reply(&transport, &url, LARGE_HISTORY_BYTES, &tools, true);
    let s = seen.lock().unwrap().clone();
    let blocks: Vec<Vec<u8>> = s.bodies.iter().map(|b| {
        let v: Value = serde_json::from_slice(b).unwrap_or(Value::Null);
        serde_json::to_vec(&v["tools"]).unwrap_or_default()
    }).collect();
    assert!(blocks.len() > 1, "more than one step");
    assert!(blocks.windows(2).all(|w| w[0] == w[1]), "the tools block is the same bytes on every step of a session");
    let first = &s.bodies[0];
    let v: Value = serde_json::from_slice(first).unwrap();
    assert_eq!(v["tools"].as_array().map(|a| a.len()).unwrap_or(0), TOOLS, "every tool is sent");
}

/// Invariant 2: the order is deterministic, so two sessions with the same tool set produce identical bytes and the first
/// step of the second session can hit the first session's cache. The tools are handed in a different order on purpose.
#[test]
fn the_same_tool_set_produces_the_same_bytes_in_any_input_order() {
    let (url, seen) = serve();
    let transport = Arc::new(UreqTransport::new());
    let tools = realistic_tools(TOOLS);
    let mut reversed = tools.clone();
    reversed.reverse();
    let one = |tools: &[Value]| {
        let c = client(&transport, &url, true);
        let mut req = TurnRequest::new("sys", vec![json!({"role":"user","content":"hi"})]);
        req.tools = tools.to_vec();
        req.reasoning_level = "high".into();
        let _ = c.stream_turn(&req, &CancelToken::new(), &mut |_| {}).unwrap();
    };
    one(&tools);
    one(&reversed);
    let s = seen.lock().unwrap().clone();
    let blocks: Vec<Vec<u8>> = s.bodies.iter().map(|b| {
        let v: Value = serde_json::from_slice(b).unwrap_or(Value::Null);
        serde_json::to_vec(&v["tools"]).unwrap_or_default()
    }).collect();
    assert_eq!(blocks[0], blocks[1], "same tool set, same bytes, whatever order the caller passes them in");
    println!("REQUEST_COST_TOOLS_STABLE tools={TOOLS} tools_bytes={} identical_across_sessions=true", blocks[0].len());
}
