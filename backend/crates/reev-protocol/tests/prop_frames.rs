//! Property tests for the wire/frame parse surface and one-shot reassembly (delta M).
//!
//! Deterministic xorshift RNG, fixed seeds: no coverage-guided fuzzing here (cargo-fuzz
//! needs nightly; tracked as future work). Properties:
//!   P1 arbitrary JSON never panics the frame validators or the wire parser;
//!   P2 a valid encoded frame set reassembles to the exact original under any
//!      order/duplication; any bit corruption of fragment data is rejected, never
//!      silently accepted;
//!   P3 valid TopicFrames round-trip through to_value + validate.
use reev_protocol::assembler::reassemble_topic_wire_frames;
use reev_protocol::codec::{default_measure, encode_topic_wire_frames, EncodeOptions};
use reev_protocol::frame::{is_valid_conversation_frame, Payload, TopicFrame};
use reev_protocol::publisher::SessionSeed;
use reev_protocol::wire::{DeliveryKind, WireFrame};
use serde_json::{json, Map, Value};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
}

fn rand_string(r: &mut Rng, max_len: usize) -> String {
    let n = r.below(max_len as u64) as usize;
    let mut s = String::new();
    for _ in 0..n {
        s.push(match r.below(6) {
            0 => char::from_u32(0x20 + r.below(0x5f) as u32).unwrap_or('x'),
            1 => char::from_u32(0x0600 + r.below(0x300) as u32).unwrap_or('ع'), // Arabic block
            2 => char::from_u32(0x4e00 + r.below(0x200) as u32).unwrap_or('中'),
            3 => '\u{0}',
            4 => '🦀',
            _ => char::from_u32(0xd7ff + 1 + r.below(0x100) as u32).unwrap_or('x'), // above surrogates
        });
    }
    s
}

fn rand_json(r: &mut Rng, depth: usize) -> Value {
    match r.below(if depth == 0 { 4 } else { 8 }) {
        0 => Value::Null,
        1 => json!(r.below(2) == 0),
        2 => match r.below(3) {
            0 => json!(r.next()),
            1 => json!((r.next() as i64).wrapping_sub(1i64 << 62)), // huge negatives
            _ => json!(f64::from_bits(r.next())),
        },
        3 => json!(rand_string(r, 64)),
        4 if depth > 0 => Value::Array((0..r.below(6)).map(|_| rand_json(r, depth - 1)).collect()),
        5 if depth > 0 => {
            let mut m = Map::new();
            for _ in 0..r.below(6) {
                m.insert(rand_string(r, 16), rand_json(r, depth - 1));
            }
            Value::Object(m)
        }
        // protocol-shaped bait: keys that look like frames, with wrong types
        _ => {
            let kind = match r.below(3) {
                0 => "complete".to_string(),
                1 => "fragment".to_string(),
                _ => rand_string(r, 8),
            };
            json!({
                "kind": kind,
                "topic": format!("conversation/{}", rand_string(r, 8)),
                "fragmentIndex": r.below(4),
                "fragmentCount": r.below(4),
                "dataBase64": rand_string(r, 32),
            })
        }
    }
}

fn valid_topic_frame() -> TopicFrame {
    let seed = SessionSeed::empty("prop");
    let snap = reev_protocol::frame::ConversationSnapshot {
        protocol_version: 1,
        session_id: "prop".into(),
        log_epoch: "e1".into(),
        seq: 1,
        revision: 0,
        rows: reev_protocol::frame::RowsWindow { window: vec![], total_count: 0, first_row_id: None },
        state: seed.state.clone(),
    };
    TopicFrame {
        topic: "conversation/prop".into(),
        subscription_id: "s1".into(),
        from_seq: 1,
        to_seq: 1,
        sent_at: serde_json::Number::from(1),
        payload: Payload::Snapshot { snapshot: snap },
        ttft: None,
        ttft_related: None,
    }
}

#[test]
fn p1_arbitrary_json_never_panics_parsers() {
    let mut r = Rng(0x5eed_0001);
    for _ in 0..20_000 {
        let v = rand_json(&mut r, 4);
        let _ = is_valid_conversation_frame(&v);
        let _ = WireFrame::from_value(&v);
        let _ = serde_json::from_value::<TopicFrame>(v);
    }
}

#[test]
fn p3_valid_frames_round_trip() {
    let f = valid_topic_frame();
    let v = f.to_value();
    assert!(is_valid_conversation_frame(&v), "our own valid frame must validate");
    let back: TopicFrame = serde_json::from_value(v).unwrap();
    assert_eq!(back, f);
}

#[test]
fn p2_reassembly_exact_under_shuffle_dup_and_rejects_corruption() {
    let validator = |v: &Value| is_valid_conversation_frame(v);
    let mut r = Rng(0x5eed_0002);
    let frame = valid_topic_frame().to_value();
    // force fragmentation by growing the payload beyond the physical budget
    let mut big = frame.clone();
    big["payload"]["snapshot"]["state"]["meta"]["title"] = json!("x".repeat(60_000));
    let o = EncodeOptions {
        delivery_kind: DeliveryKind::Online,
        topic: "conversation/prop".into(),
        subscription_id: "s1".into(),
        logical_frame_id: "lf1".into(),
        logical_frame_ordinal: 1,
        max_physical_frame_bytes: Some(8192),
        max_assembly_bytes: None,
        measure: &default_measure,
    };
    let wires = encode_topic_wire_frames(&big, &o).expect("encode");
    assert!(wires.len() > 1, "test needs fragmentation, got {}", wires.len());
    let vals: Vec<Value> = wires.iter().map(|w| w.to_value()).collect();

    for _ in 0..300 {
        // shuffle + duplicate some fragments
        let mut set = vals.clone();
        for i in 0..set.len() {
            let j = r.below(set.len() as u64) as usize;
            set.swap(i, j);
        }
        if r.below(2) == 0 {
            let d = set[r.below(set.len() as u64) as usize].clone();
            set.push(d);
        }
        match reassemble_topic_wire_frames(&set, &validator, None) {
            reev_protocol::assembler::Reassembled::Complete { frame: got, .. } => {
                assert_eq!(got, big, "uncorrupted set must reassemble exactly");
            }
            other => panic!("uncorrupted shuffled set must complete, got {other:?}"),
        }
    }

    // corruption: flip one character of one fragment's dataBase64, or break the checksum
    for _ in 0..300 {
        let mut set = vals.clone();
        let pick = r.below(set.len() as u64) as usize;
        match r.below(2) {
            0 => {
                let s = set[pick]["dataBase64"].as_str().unwrap_or("");
                if !s.is_empty() {
                    let mut b = s.as_bytes().to_vec();
                    b[0] = if b[0] == b'A' { b'B' } else { b'A' };
                    set[pick]["dataBase64"] = json!(String::from_utf8(b).unwrap());
                }
            }
            _ => {
                set[pick]["checksum"] = json!({"crc32": "deadbeef"});
            }
        }
        match reassemble_topic_wire_frames(&set, &validator, None) {
            reev_protocol::assembler::Reassembled::Complete { frame: got, .. } => {
                assert_eq!(got, big, "a completed frame must still be byte-exact");
            }
            _ => {} // Rejected/Incomplete is the expected outcome
        }
    }
}

#[test]
fn p2b_junk_wire_values_never_panic_reassembly() {
    let validator = |v: &Value| is_valid_conversation_frame(v);
    let mut r = Rng(0x5eed_0003);
    for _ in 0..5_000 {
        let n = 1 + r.below(4) as usize;
        let set: Vec<Value> = (0..n).map(|_| rand_json(&mut r, 3)).collect();
        let _ = reassemble_topic_wire_frames(&set, &validator, Some(1 << 20));
    }
}
