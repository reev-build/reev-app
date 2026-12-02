//! Golden oracles recorded from the reference TypeScript (PH0.4 captures, REEV 3.16.2):
//! the Rust encoder must reproduce the exact wire JSON and sizes; the Rust assembler must
//! reproduce the recorded reassembly outcomes.
mod common;
use common::*;
use reev_protocol::assembler::*;
use reev_protocol::codec::*;
use reev_protocol::limits::*;
use reev_protocol::wire::{DeliveryKind, WireFrame};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const FRAMES: &[&str] = &[
    "small-delta",
    "empty-append",
    "arabic-and-emoji",
    "newline-and-quotes",
    "fragmented-small-limit",
    "fragmented-multibyte",
    "fragmented-1MiB-class",
    "fragmented-multibyte-1MiB-class",
];

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn recovered_logical(g: &Value) -> Value {
    let wires: Vec<Value> = g["wires"].as_array().unwrap().clone();
    match reassemble_topic_wire_frames(&wires, &valid, None) {
        Reassembled::Complete { frame, .. } => frame,
        other => panic!("{other:?}"),
    }
}

fn expected_logical(g: &Value) -> Value {
    if g["logicalFrame"]["payload"].is_string() {
        recovered_logical(g)
    } else {
        g["logicalFrame"].clone()
    }
}

#[test]
fn encoder_reproduces_reference_wires_and_sizes() {
    for name in FRAMES {
        let g = fixture(&format!("{name}.json"));
        let id = g["options"]["logicalFrameId"].as_str().unwrap();
        let max = g["options"]["maxPhysicalFrameBytes"]
            .as_u64()
            .map(|n| n as usize);
        // Big cases elide the payload in the fixture: recover the logical frame from the
        // reference wires, check its recorded bytes + sha256, then re-encode it.
        let logical = if g["logicalFrame"]["payload"].is_string() {
            recovered_logical(&g)
        } else {
            g["logicalFrame"].clone()
        };
        let wires = encode(&logical, id, max);
        let got: Vec<Value> = wires.iter().map(|w| w.to_value()).collect();
        assert_eq!(
            got.len() as u64,
            g["wireCount"].as_u64().unwrap(),
            "{name}: wire count"
        );
        assert!(
            Value::Array(got) == g["wires"],
            "{name}: wires differ from reference"
        );
        for (w, p) in wires.iter().zip(g["physical"].as_array().unwrap()) {
            let e = measure_topic_notification_envelope_bytes(&w.to_value());
            assert_eq!(
                e.cli_ndjson as u64,
                p["cliNdjsonBytes"].as_u64().unwrap(),
                "{name}: cli"
            );
            assert_eq!(
                e.channel_socket as u64,
                p["channelSocketBytes"].as_u64().unwrap(),
                "{name}: channel"
            );
            assert_eq!(
                e.mobile_relay as u64,
                p["mobileRelayBytes"].as_u64().unwrap(),
                "{name}: relay"
            );
            assert_eq!(
                e.max() as u64,
                p["maxBytes"].as_u64().unwrap(),
                "{name}: max"
            );
        }
        let bytes = serde_json::to_vec(&logical).unwrap();
        assert_eq!(
            bytes.len() as u64,
            g["logicalFrameBytes"].as_u64().unwrap(),
            "{name}: logical bytes"
        );
        assert_eq!(
            hex(&Sha256::digest(&bytes)),
            g["logicalFrameSha256"].as_str().unwrap(),
            "{name}: logical sha256"
        );
    }
}

#[test]
fn assembler_and_oneshot_reassemble_reference_wires() {
    for name in FRAMES {
        let g = fixture(&format!("{name}.json"));
        let wires: Vec<Value> = g["wires"].as_array().unwrap().clone();
        // strict typed parse of every reference wire
        for w in &wires {
            WireFrame::from_value(w).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
        let r = reassemble_topic_wire_frames(&wires, &valid, None);
        assert!(
            r == Reassembled::Complete {
                frame: expected_logical(&g),
                delivery_kind: DeliveryKind::Online
            },
            "{name}: oneshot"
        );
        let v: &dyn Fn(&Value) -> bool = &valid;
        let mut a = Assembler::new(v, AssemblerOptions::default());
        let mut done = None;
        for w in &wires {
            for e in a.accept(w, 0) {
                match e {
                    AssemblyEvent::Complete { frame, .. } => done = Some(frame),
                    AssemblyEvent::Fault(f) => panic!("{name}: fault {f:?}"),
                }
            }
        }
        assert!(
            done.as_ref() == Some(&expected_logical(&g)),
            "{name}: assembler"
        );
        assert_eq!(a.stats(), (0, 0), "{name}: staging released");
    }
}

#[test]
fn reference_reassembly_cases() {
    let g = fixture("reassembly-cases.json");
    let wires: Vec<Value> = g["wires"].as_array().unwrap().clone();
    let cases = &g["cases"];
    let frame = &cases["inOrder"]["frame"];

    assert_eq!(
        reassemble_topic_wire_frames(&wires, &valid, None),
        Reassembled::Complete {
            frame: frame.clone(),
            delivery_kind: DeliveryKind::Online
        }
    );
    let mut rev: Vec<Value> = wires.iter().rev().cloned().collect();
    rev.insert(1, rev[0].clone());
    assert_eq!(
        reassemble_topic_wire_frames(&rev, &valid, None),
        Reassembled::Complete {
            frame: cases["reversedWithDuplicate"]["frame"].clone(),
            delivery_kind: DeliveryKind::Online
        }
    );

    let missing: Vec<Value> = wires
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != 1)
        .map(|(_, w)| w.clone())
        .collect();
    assert_eq!(
        reassemble_topic_wire_frames(&missing, &valid, None),
        Reassembled::Incomplete {
            logical_frame_id: "logical-wire".into(),
            missing_indexes: vec![1]
        }
    );

    let tampered: Vec<Value> = wires
        .iter()
        .cloned()
        .map(|mut w| {
            w["checksum"]["value"] = json!("00000000");
            w
        })
        .collect();
    assert_eq!(
        reassemble_topic_wire_frames(&tampered, &valid, None),
        Reassembled::Rejected {
            reason_code: cases["checksumTampered"]["reasonCode"]
                .as_str()
                .unwrap()
                .into()
        }
    );

    let longer: Vec<Value> = wires
        .iter()
        .cloned()
        .map(|mut w| {
            let n = w["logicalBytes"].as_u64().unwrap();
            w["logicalBytes"] = json!(n + 1);
            w
        })
        .collect();
    assert_eq!(
        reassemble_topic_wire_frames(&longer, &valid, None),
        Reassembled::Rejected {
            reason_code: cases["logicalBytesTampered"]["reasonCode"]
                .as_str()
                .unwrap()
                .into()
        }
    );

    assert_eq!(
        reassemble_topic_wire_frames(&[], &valid, None),
        Reassembled::Rejected {
            reason_code: "proto.frameAssemblyEmpty".into()
        }
    );
}

#[test]
fn max_frame_boundary_matches_reference() {
    let b = fixture("boundary-max-frame-bytes.json");
    let max = b["hardMax"].as_u64().unwrap() as usize;
    assert_eq!(max, MAX_FRAME_BYTES);
    let over_len = b["firstAppendLengthOverMax"].as_u64().unwrap() as usize;
    let at = encode(&delta_frame(&"x".repeat(over_len - 1)), "l", None);
    assert_eq!(
        at.len() as u64,
        b["encodeAtBoundaryWireCount"].as_u64().unwrap()
    );
    assert_eq!(
        cli_bytes(&at[0]),
        b["atBoundaryBytes"].as_u64().unwrap() as usize
    );
    let over = encode(&delta_frame(&"x".repeat(over_len)), "l", None);
    assert_eq!(
        over.len() as u64,
        b["encodeOverBoundaryWireCount"].as_u64().unwrap()
    );
    assert!(over
        .iter()
        .all(|w| matches!(w, WireFrame::Fragment { .. }) && cli_bytes(w) <= max));
    // one byte before
    let before = encode(&delta_frame(&"x".repeat(over_len - 2)), "l", None);
    assert_eq!(before.len(), 1);
    assert_eq!(cli_bytes(&before[0]), max - 1);
}
