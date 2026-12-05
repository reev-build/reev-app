//! Streaming parser fuzz: SSE framing and the three decoders under arbitrary chunking, split UTF-8 (Arabic),
//! malformed frames and random byte damage. Deterministic PRNG, so a failure reproduces.
use reev_agent_models::anthropic::AnthropicDecoder;
use reev_agent_models::decode::Decoder;
use reev_agent_models::openai::{ChatDecoder, ResponsesDecoder};
use reev_agent_models::sse::{SseEvent, SseParser};
use reev_agent_models::types::StreamEvent;
use serde_json::{json, Value};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 }
    fn below(&mut self, n: usize) -> usize { (self.next() % n.max(1) as u64) as usize }
}
fn sse(events: &[(&str, Value)]) -> String {
    events.iter().map(|(e, d)| if e.is_empty() { format!("data: {d}\n\n") } else { format!("event: {e}\ndata: {d}\n\n") }).collect()
}
fn split_random(bytes: &[u8], rng: &mut Rng) -> Vec<Vec<u8>> {
    let mut out = vec![];
    let mut i = 0;
    while i < bytes.len() { let n = 1 + rng.below(9); let e = (i + n).min(bytes.len()); out.push(bytes[i..e].to_vec()); i = e; }
    out
}
fn parse(chunks: &[Vec<u8>]) -> Vec<SseEvent> {
    let mut p = SseParser::new();
    let mut ev = vec![];
    for c in chunks { ev.extend(p.feed(c)); }
    ev.extend(p.finish());
    ev
}

const AR: &str = "بِسْمِ اللَّهِ، مرحباً يا أحمد 👋 كيف حالك؟ ١٢٣ ثم English، ثم عربي تاني";

#[test]
fn any_chunking_gives_the_same_events_as_one_chunk() {
    let src = format!("event: a\ndata: {AR}\n\n: ping\n\nid: 7\ndata: x\ndata: {AR}\r\n\r\nevent: b\r\ndata: {{\"k\":\"{AR}\"}}\r\r");
    let whole = parse(&[src.as_bytes().to_vec()]);
    assert!(whole.len() >= 3);
    let mut rng = Rng(0x9E3779B97F4A7C15);
    for _ in 0..300 {
        assert_eq!(parse(&split_random(src.as_bytes(), &mut rng)), whole);
    }
    // worst case: one byte per chunk, splitting every Arabic letter's two bytes and the emoji's four
    let ones: Vec<Vec<u8>> = src.bytes().map(|b| vec![b]).collect();
    assert_eq!(parse(&ones), whole);
    assert!(whole[0].data.contains("👋"));
}

#[test]
fn malformed_frames_never_panic_and_follow_the_spec() {
    let cases: Vec<(&[u8], usize)> = vec![
        (b"data\n\n", 1),                 // field without colon: empty data
        (b"data:x\n\n", 1),               // no space after colon
        (b"data:  two spaces\n\n", 1),
        (b":only a comment\n\n", 0),
        (b"\n\n\n\n", 0),
        (b"retry: 1000\n\n", 0),          // unknown field, no data
        (b"event: only\n\n", 1),
        (b"data: a\n", 1),                // unterminated final event is flushed at end of stream (deliberate: some gateways omit the last blank line)
        (b"\xff\xfe data: \xc3\n\n", 0),  // invalid UTF-8, no data field
        (b"data: \xd8\n\n", 1),           // lone lead byte inside data: lossy, not a panic
        (b"data: \xef\xbb\xbfx\n\n", 1),  // BOM mid-stream
    ];
    for (bytes, want) in cases {
        let ev = parse(&[bytes.to_vec()]);
        assert_eq!(ev.len(), want, "{:?}", String::from_utf8_lossy(bytes));
    }
    let big = format!("data: {}\n\n", "ع".repeat(2_000_000));
    assert_eq!(parse(&[big.into_bytes()])[0].data.chars().count(), 2_000_000);
}

fn anthropic_stream() -> String {
    sse(&[
        ("message_start", json!({"type":"message_start","message":{"usage":{"input_tokens":120,"cache_read_input_tokens":80,"output_tokens":1}}})),
        ("content_block_start", json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":AR}})),
        ("content_block_stop", json!({"type":"content_block_stop","index":0})),
        ("content_block_start", json!({"type":"content_block_start","index":1,"content_block":{"type":"tool_use","id":"t1","name":"read","input":{}}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"{\"path\":\"/ملف"}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"ات/ا.txt\"}"}})),
        ("content_block_stop", json!({"type":"content_block_stop","index":1})),
        ("message_delta", json!({"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":42}})),
        ("message_stop", json!({"type":"message_stop"})),
    ])
}
fn chat_stream() -> String {
    let chunk = |d: Value, fin: Option<&str>| json!({"choices":[{"index":0,"delta":d,"finish_reason":fin}]});
    let mut s = sse(&[
        ("", chunk(json!({"role":"assistant","content":AR}), None)),
        ("", chunk(json!({"tool_calls":[{"index":0,"id":"c1","type":"function","function":{"name":"read","arguments":"{\"path\":\"/ملف"}}]}), None)),
        ("", chunk(json!({"tool_calls":[{"index":0,"function":{"arguments":"ات/ا.txt\"}"}}]}), None)),
        ("", chunk(json!({}), Some("tool_calls"))),
        ("", json!({"choices":[],"usage":{"prompt_tokens":100,"completion_tokens":20,"prompt_tokens_details":{"cached_tokens":64}}})),
    ]);
    s += "data: [DONE]\n\n";
    s
}
fn responses_stream() -> String {
    sse(&[
        ("response.output_text.delta", json!({"type":"response.output_text.delta","item_id":"m1","output_index":0,"delta":AR})),
        ("response.output_item.added", json!({"type":"response.output_item.added","output_index":1,"item":{"type":"function_call","id":"f1","call_id":"c1","name":"read","arguments":""}})),
        ("response.function_call_arguments.delta", json!({"type":"response.function_call_arguments.delta","item_id":"f1","output_index":1,"delta":"{\"path\":\"/ملفات/ا.txt\"}"})),
        ("response.output_item.done", json!({"type":"response.output_item.done","output_index":1,"item":{"type":"function_call","id":"f1","call_id":"c1","name":"read","arguments":"{\"path\":\"/ملفات/ا.txt\"}"}})),
        ("response.completed", json!({"type":"response.completed","response":{"status":"completed","usage":{"input_tokens":100,"output_tokens":20,"input_tokens_details":{"cached_tokens":64}}}})),
    ])
}

type Mk = fn() -> Box<dyn Decoder>;
fn decoders() -> Vec<(&'static str, Mk, String)> {
    vec![("anthropic", || Box::new(AnthropicDecoder::new()), anthropic_stream()),
         ("chat", || Box::new(ChatDecoder::new()), chat_stream()),
         ("responses", || Box::new(ResponsesDecoder::new()), responses_stream())]
}
/// Run bytes through parser + decoder like the client does. Returns (text, tool inputs, Ok/Err of the turn).
fn drive(mk: Mk, chunks: &[Vec<u8>]) -> (String, Vec<Value>, Result<(), String>) {
    let mut dec = mk();
    let mut p = SseParser::new();
    let (mut text, mut tools) = (String::new(), vec![]);
    let mut sink = |e: StreamEvent| match e { StreamEvent::TextDelta(t) => text += &t, StreamEvent::ToolCallDone { input, .. } => tools.push(input), _ => {} };
    let mut res: Result<(), String> = Ok(());
    'outer: for c in chunks {
        for ev in p.feed(c) { if let Err(e) = dec.feed(&ev, &mut sink) { res = Err(e.to_string()); break 'outer; } }
    }
    if res.is_ok() {
        for ev in p.finish() { if let Err(e) = dec.feed(&ev, &mut sink) { res = Err(e.to_string()); break; } }
    }
    if res.is_ok() { res = dec.finish(&mut sink).map(|_| ()).map_err(|e| e.to_string()); }
    drop(sink);
    (text, tools, res)
}

#[test]
fn every_decoder_gives_identical_output_for_any_chunking_with_split_arabic() {
    let mut rng = Rng(0xDEADBEEFCAFEF00D);
    for (name, mk, stream) in decoders() {
        let (t0, tools0, r0) = drive(mk, &[stream.as_bytes().to_vec()]);
        assert!(r0.is_ok(), "{name}: {r0:?}");
        assert_eq!(t0, AR, "{name}");
        assert_eq!(tools0, vec![json!({"path":"/ملفات/ا.txt"})], "{name}");
        for _ in 0..200 {
            let (t, tools, r) = drive(mk, &split_random(stream.as_bytes(), &mut rng));
            assert!(r.is_ok() && t == t0 && tools == tools0, "{name}: {r:?}");
        }
        let ones: Vec<Vec<u8>> = stream.bytes().map(|b| vec![b]).collect();
        let (t, tools, r) = drive(mk, &ones);
        assert!(r.is_ok() && t == t0 && tools == tools0, "{name} one byte at a time");
    }
}

#[test]
fn truncated_streams_are_errors_at_every_cut_point_never_a_silent_success_or_panic() {
    // A cut only counts as a complete turn once the event that carries the stop reason / completion is whole.
    let terminal = [("anthropic", "event: message_delta"), ("chat", "\"finish_reason\":\"tool_calls\""), ("responses", "event: response.completed")];
    for (name, mk, stream) in decoders() {
        let marker = terminal.iter().find(|t| t.0 == name).unwrap().1;
        let at = stream.find(marker).unwrap();
        let complete_from = at + stream[at..].find("\n\n").unwrap();
        let b = stream.as_bytes();
        for cut in 0..b.len() {
            let (_t, _tools, r) = drive(mk, &[b[..cut].to_vec()]);
            if cut < complete_from { assert!(r.is_err(), "{name}: cut at {cut} of {} looked like a complete turn", b.len()); }
        }
        assert!(drive(mk, &[b[..complete_from].to_vec()]).2.is_ok(), "{name}: whole terminal event, missing only the trailing blank line");
    }
}

#[test]
fn random_byte_damage_never_panics_and_never_invents_a_tool_call_from_broken_json() {
    let mut rng = Rng(0x1234_5678_9ABC_DEF1);
    for (name, mk, stream) in decoders() {
        for round in 0..400 {
            let mut b = stream.clone().into_bytes();
            for _ in 0..1 + rng.below(4) {
                let i = rng.below(b.len());
                match rng.below(4) { 0 => b[i] = rng.below(256) as u8, 1 => { b.remove(i); } 2 => b.insert(i, rng.below(256) as u8), _ => { let n = rng.below(40); b.truncate(b.len().saturating_sub(n).max(1)); } }
            }
            let (_t, tools, _r) = drive(mk, &split_random(&b, &mut rng));
            for t in tools { assert!(t.is_object(), "{name} round {round}: tool input must be a JSON object, got {t}"); }
        }
    }
}

#[test]
fn truncated_tool_arguments_are_flagged_not_repaired() {
    let s = anthropic_stream().replace("ات/ا.txt\\\"}", "ات");
    let (_t, tools, _r) = drive(|| Box::new(AnthropicDecoder::new()), &[s.into_bytes()]);
    assert_eq!(tools.len(), 1, "{tools:?}");
    assert!(tools[0].get("path").is_none(), "the cut JSON must not be completed into a real call: {}", tools[0]);
    assert!(tools[0]["_arguments_error"].as_str().unwrap().contains("cut off"));
    assert!(tools[0]["_raw_arguments"].as_str().unwrap().starts_with("{\"path\""));
}

#[test]
fn unknown_and_garbage_events_are_ignored_or_rejected_without_panic() {
    let junk = "event: ping\ndata: {}\n\nevent: weird\ndata: not json at all\n\ndata: [DONE]\n\ndata: {\"type\":\"nope\"}\n\ndata: 12\n\ndata: null\n\ndata: []\n\n";
    for (_name, mk, _s) in decoders() {
        let (_t, tools, _r) = drive(mk, &[junk.as_bytes().to_vec()]);
        assert!(tools.is_empty());
    }
}

// A gateway that sends the first `content_block_delta` without a preceding `content_block_start` (Z.AI and some
// Anthropic-compatible proxies do this on the first block). The text used to be dropped silently: the delta hit the
// `idx()` miss and returned Ok(false), so the turn came out empty and the reply looked like a blank assistant turn.
#[test]
fn anthropic_delta_without_a_start_block_keeps_its_text() {
    let s = sse(&[
        ("content_block_delta", json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"مرحبا"}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":" there"}})),
        ("content_block_stop", json!({"type":"content_block_stop","index":0})),
        ("message_delta", json!({"type":"message_delta","delta":{"stop_reason":"end_turn"}})),
    ]);
    let (text, tools, res) = drive(|| Box::new(AnthropicDecoder::new()), &[s.into_bytes()]);
    assert!(res.is_ok(), "{res:?}");
    assert_eq!(text, "مرحبا there");
    assert!(tools.is_empty());
}

#[test]
fn anthropic_thinking_delta_without_a_start_block_keeps_its_text() {
    let s = sse(&[
        ("content_block_delta", json!({"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"hmm"}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"sig"}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"answer"}})),
        ("message_delta", json!({"type":"message_delta","delta":{"stop_reason":"end_turn"}})),
    ]);
    let mut dec = AnthropicDecoder::new();
    let mut seen = vec![];
    let mut sink = |e: StreamEvent| seen.push(e);
    for ev in parse(&[s.into_bytes()]) { dec.feed(&ev, &mut sink).expect("feed"); }
    let turn = dec.finish(&mut sink).expect("finish");
    drop(sink);
    assert!(seen.iter().any(|e| matches!(e, StreamEvent::ThinkingDelta(t) if t == "hmm")), "{seen:?}");
    assert!(seen.iter().any(|e| matches!(e, StreamEvent::TextDelta(t) if t == "answer")), "{seen:?}");
    assert_eq!(turn.text(), "answer");
    assert!(turn.content.iter().any(|b| b["thinking"] == "hmm" && b["signature"] == "sig"), "{:?}", turn.content);
}

// The lazy open covers text and thinking only. An orphan `input_json_delta` has no id and no name, so inventing a tool
// call from it would be worse than dropping it: it must stay ignored.
#[test]
fn anthropic_orphan_tool_delta_does_not_invent_a_call() {
    let s = sse(&[
        ("content_block_delta", json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"path\":\"a\"}"}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"no tool"}})),
        ("message_delta", json!({"type":"message_delta","delta":{"stop_reason":"end_turn"}})),
    ]);
    let (text, tools, res) = drive(|| Box::new(AnthropicDecoder::new()), &[s.into_bytes()]);
    assert!(res.is_ok(), "{res:?}");
    assert_eq!(text, "no tool");
    assert!(tools.is_empty(), "{tools:?}");
}
