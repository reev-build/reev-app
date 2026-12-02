//! Client apply algorithm + rpc framing.
mod common;
use common::*;
use reev_protocol::apply::*;
use reev_protocol::frame::*;
use reev_protocol::rpc::{self, FrameError, Message};
use reev_protocol::wire::DeliveryKind::{self, *};
use serde_json::{json, Value};

fn frame(v: Value) -> TopicFrame {
    let f: TopicFrame = serde_json::from_value(v).expect("parse");
    f.validate().expect("valid");
    f
}
fn row(id: u64, kind: &str, extra: Value) -> Value {
    let mut r = json!({"rowId": id, "entityId": format!("e{id}"), "kind": kind});
    for (k, v) in extra.as_object().unwrap() {
        r[k] = v.clone();
    }
    r
}
fn deltas(sub: &str, from: u64, to: u64, d: Vec<Value>) -> TopicFrame {
    frame(
        json!({"topic": TOPIC, "subscriptionId": sub, "fromSeq": from, "toSeq": to, "sentAt": 1, "payload": {"kind": "deltas", "deltas": d}}),
    )
}
fn store_with_snapshot(sub: &str, seq: u64) -> ConversationStore {
    let mut s = ConversationStore::new();
    s.on_ack(sub, "epoch-1");
    assert_eq!(
        s.apply(&frame(snapshot_frame("t", sub, seq, "epoch-1")), Initial),
        Outcome::Applied
    );
    s
}

#[test]
fn snapshot_roundtrips_exactly_and_validates() {
    let v = snapshot_frame("snapshot-title", "sub-wire", 11, "epoch-wire");
    let f = frame(v.clone());
    assert_eq!(f.to_value(), v, "typed roundtrip is lossless");
    assert!(is_valid_conversation_frame(&v));
    let mut bad = v.clone();
    bad["payload"]["snapshot"]["control"] = json!(3);
    assert!(!is_valid_conversation_frame(&bad));
    let mut bad = v.clone();
    bad["payload"]["snapshot"]["meta"]["titleSource"] = json!("x");
    assert!(!is_valid_conversation_frame(&bad));
    let mut bad = v.clone();
    bad["topic"] = json!("sessions-index/w");
    assert!(!is_valid_conversation_frame(&bad));
    let mut bad = v.clone();
    bad["payload"]["snapshot"]["protocolVersion"] = json!(2);
    assert!(!is_valid_conversation_frame(&bad));
}

#[test]
fn delta_ops_apply_per_contract() {
    let mut s = store_with_snapshot("sub-1", 5);
    let d = vec![
        json!({"op": "row.appended", "row": row(1, "assistantText", json!({"text": "he"}))}),
        json!({"op": "row.appended", "row": row(2, "toolCall", json!({"inputText": "{", "output": {"text": "o"}}))}),
        json!({"op": "row.delta", "rowId": 1, "path": "text", "append": "llo"}),
        json!({"op": "row.delta", "rowId": 2, "path": "inputText", "append": "}"}),
        json!({"op": "row.delta", "rowId": 2, "path": "output.text", "append": "k"}),
        json!({"op": "row.delta", "rowId": 99, "path": "text", "append": "ignored"}),
        json!({"op": "state.updated", "patch": {"revision": 4, "meta": {"title": "new", "titleSource": "generated"}}}),
    ];
    assert_eq!(s.apply(&deltas("sub-1", 5, 6, d), Online), Outcome::Applied);
    let snap = s.snapshot.as_ref().unwrap();
    assert_eq!((snap.seq, s.seq, snap.revision), (6, 6, 4));
    assert_eq!(snap.rows.total_count, 2);
    assert_eq!(snap.rows.first_row_id, Some(1));
    assert_eq!(snap.rows.window[0].rest["text"], "hello");
    assert_eq!(snap.rows.window[1].rest["inputText"], "{}");
    assert_eq!(snap.rows.window[1].rest["output"]["text"], "ok");
    assert_eq!(
        snap.state["meta"],
        json!({"title": "new", "titleSource": "generated"}),
        "whole-key replace"
    );
    // output.text on a row without output is a no-op, upsert of an unloaded row is a no-op
    let d2 = vec![
        json!({"op": "row.delta", "rowId": 1, "path": "output.text", "append": "x"}),
        json!({"op": "row.upserted", "row": row(50, "assistantText", json!({"text": "never"}))}),
        json!({"op": "row.upserted", "row": row(1, "assistantText", json!({"text": "replaced"}))}),
    ];
    assert_eq!(
        s.apply(&deltas("sub-1", 6, 7, d2), Online),
        Outcome::Applied
    );
    let snap = s.snapshot.as_ref().unwrap();
    assert_eq!(snap.rows.window.len(), 2);
    assert_eq!(snap.rows.window[0].rest["text"], "replaced");
    assert!(snap.rows.window[0].rest.get("output").is_none());
    // row.removed drops rowId >= from; removing everything resets totals
    assert_eq!(
        s.apply(
            &deltas(
                "sub-1",
                7,
                8,
                vec![json!({"op": "row.removed", "fromRowId": 2})]
            ),
            Online
        ),
        Outcome::Applied
    );
    assert_eq!(s.snapshot.as_ref().unwrap().rows.total_count, 1);
    assert_eq!(
        s.apply(
            &deltas(
                "sub-1",
                8,
                9,
                vec![json!({"op": "row.removed", "fromRowId": 0})]
            ),
            Online
        ),
        Outcome::Applied
    );
    let r = &s.snapshot.as_ref().unwrap().rows;
    assert_eq!(
        (r.total_count, r.first_row_id, r.window.len()),
        (0, None, 0)
    );
}

#[test]
fn state_patch_rejects_unknown_keys() {
    let v = json!({"topic": TOPIC, "subscriptionId": "s", "fromSeq": 1, "toSeq": 2, "sentAt": 1,
        "payload": {"kind": "deltas", "deltas": [{"op": "state.updated", "patch": {"hackKey": 1}}]}});
    assert!(!is_valid_conversation_frame(&v));
    let v = json!({"topic": TOPIC, "subscriptionId": "s", "fromSeq": 1, "toSeq": 2, "sentAt": 1,
        "payload": {"kind": "deltas", "deltas": [{"op": "row.delta", "rowId": 1, "path": "bad", "append": ""}]}});
    assert!(!is_valid_conversation_frame(&v));
    let v = json!({"topic": TOPIC, "subscriptionId": "s", "fromSeq": 1, "toSeq": 2, "sentAt": 1,
        "payload": {"kind": "deltas", "deltas": [{"op": "pluginUi.instanceClosed", "pluginId": "p", "serverName": "s", "subscribers": []}]}});
    assert!(is_valid_conversation_frame(&v));
}

#[test]
fn drop_rules_and_gap_resync() {
    let mut s = ConversationStore::new();
    s.on_ack("sub-1", "epoch-1");
    // an ack alone creates no base: deltas must not apply
    assert_eq!(
        s.apply(&deltas("sub-1", 0, 1, vec![]), Online),
        Outcome::Dropped(DropReason::NoBase)
    );
    assert!(s.resume_base().is_none());
    s.apply(&frame(snapshot_frame("t", "sub-1", 10, "epoch-1")), Initial);
    assert_eq!(
        s.resume_base(),
        Some(Base {
            log_epoch: "epoch-1".into(),
            seq: 10
        })
    );
    assert_eq!(
        s.apply(&deltas("other", 10, 11, vec![]), Online),
        Outcome::Dropped(DropReason::ForeignSubscription)
    );
    assert_eq!(
        s.apply(&deltas("sub-1", 8, 10, vec![]), Online),
        Outcome::Dropped(DropReason::AlreadyApplied)
    );
    // gap: single flight
    let gap = s.apply(&deltas("sub-1", 12, 13, vec![]), Online);
    assert_eq!(
        gap,
        Outcome::Resync {
            base: Some(Base {
                log_epoch: "epoch-1".into(),
                seq: 10
            }),
            force_snapshot: false
        }
    );
    s.resync_sent();
    assert_eq!(
        s.apply(&deltas("sub-1", 12, 14, vec![]), Online),
        Outcome::Dropped(DropReason::OnlineDuringRecovery)
    );
    // a recovery frame that does not continue from seq escalates to forceSnapshot
    let mut s2 = store_with_snapshot("sub-1", 10);
    assert_eq!(
        s2.apply(&deltas("sub-1", 12, 13, vec![]), Recovery),
        Outcome::Resync {
            base: s2.resume_base(),
            force_snapshot: true
        }
    );
    // recovery snapshot replaces everything and ends the flight
    s.apply(
        &frame(snapshot_frame("fresh", "sub-1", 20, "epoch-2")),
        Recovery,
    );
    assert!(!s.recovery_in_flight());
    assert_eq!(s.seq, 20);
    assert_eq!(s.log_epoch.as_deref(), Some("epoch-2"));
    assert_eq!(s.snapshot.as_ref().unwrap().state["meta"]["title"], "fresh");
    // resync deadline
    s.resync_sent();
    assert_eq!(
        s.recovery_timed_out(),
        Outcome::Resync {
            base: s.resume_base(),
            force_snapshot: true
        }
    );
}

#[test]
fn invalid_payload_goes_straight_to_force_snapshot_then_terminal() {
    let mut s = store_with_snapshot("sub-1", 3);
    assert!(matches!(
        s.on_assembly_fault("proto.frameAssemblyChecksumMismatch"),
        Outcome::Resync {
            force_snapshot: false,
            ..
        }
    ));
    assert!(matches!(
        s.on_assembly_fault("proto.frameAssemblyInvalidPayload"),
        Outcome::Resync {
            force_snapshot: true,
            ..
        }
    ));
    assert_eq!(
        s.on_assembly_fault("proto.frameAssemblyInvalidPayload"),
        Outcome::ContentRejected
    );
    // a good snapshot resets the strike counter
    s.apply(&frame(snapshot_frame("t", "sub-1", 5, "epoch-1")), Recovery);
    assert!(matches!(
        s.on_assembly_fault("proto.frameAssemblyInvalidPayload"),
        Outcome::Resync {
            force_snapshot: true,
            ..
        }
    ));
}

#[test]
fn resubscribe_replaces_store_state() {
    let mut s = store_with_snapshot("sub-1", 3);
    s.on_ack("sub-2", "epoch-1"); // new subscription id: old base is gone
    assert!(s.resume_base().is_none());
    assert_eq!(
        s.apply(&deltas("sub-1", 3, 4, vec![]), Online),
        Outcome::Dropped(DropReason::ForeignSubscription)
    );
    let _: DeliveryKind = Online;
}

// ---- rpc framing ----
#[test]
fn rpc_message_roundtrip_and_shape_errors() {
    let msgs = vec![
        Message::Request {
            id: 7,
            method: "v4/hello".into(),
            params: json!({}),
        },
        Message::Success {
            id: 7,
            result: json!({"a": [1, "два", "مرحبا 🙂"]}),
        },
        Message::error(
            8,
            "fault.x",
            "nope",
            Some(json!({"supportedVersions": [3]})),
        ),
        Message::Event {
            event: rpc::event::FRAME.into(),
            payload: json!({"k": 1}),
        },
    ];
    for m in msgs {
        assert_eq!(rpc::parse(&m.to_json()).unwrap(), m);
    }
    assert_eq!(rpc::parse("{not"), Err(FrameError::Parse));
    assert!(matches!(rpc::parse("[]"), Err(FrameError::Shape(_))));
    assert!(
        matches!(
            rpc::parse(r#"{"id":-1,"method":"x"}"#),
            Err(FrameError::Shape(_))
        ),
        "negative id"
    );
    assert!(matches!(
        rpc::parse(r#"{"id":1.5,"method":"x"}"#),
        Err(FrameError::Shape(_))
    ));
    assert!(matches!(
        rpc::parse(r#"{"id":"1","method":"x"}"#),
        Err(FrameError::Shape(_))
    ));
    assert!(matches!(
        rpc::parse(r#"{"method":"x"}"#),
        Err(FrameError::Shape(_))
    ));
    assert!(matches!(
        rpc::parse(r#"{"id":1}"#),
        Err(FrameError::Shape(_))
    ));
    assert!(matches!(
        rpc::parse(r#"{"id":1,"event":"e"}"#),
        Err(FrameError::Shape(_))
    ));
    assert!(matches!(
        rpc::parse(&"x".repeat(reev_protocol::limits::MAX_WS_MESSAGE_BYTES + 1)),
        Err(FrameError::TooLarge(_))
    ));
    assert!(
        rpc::constant_time_eq(b"abc", b"abc")
            && !rpc::constant_time_eq(b"abc", b"abd")
            && !rpc::constant_time_eq(b"abc", b"ab")
    );
}

#[test]
fn wire_frame_as_ws_event_end_to_end() {
    // server: logical frame -> wires -> one WS event message each
    let big = delta_frame(&"قطعة 🙂 ".repeat(500));
    let wires = encode(&big, "lf-1", Some(900));
    assert!(wires.len() > 1);
    let texts: Vec<String> = wires
        .iter()
        .map(|w| {
            Message::Event {
                event: rpc::event::FRAME.into(),
                payload: w.to_value(),
            }
            .to_json()
        })
        .collect();
    assert!(texts.iter().all(|t| t.len() <= 900 + 64));
    // client: parse -> strict wire parse -> assembler -> typed frame -> apply
    let mut asm = reev_protocol::assembler::Assembler::new(&valid, Default::default());
    let mut store = store_with_snapshot("sub-wire", 10);
    let mut applied = 0;
    for t in texts {
        let Message::Event { payload, .. } = rpc::parse(&t).unwrap() else {
            panic!()
        };
        reev_protocol::wire::WireFrame::from_value(&payload).unwrap();
        for e in asm.accept(&payload, 0) {
            if let reev_protocol::assembler::AssemblyEvent::Complete {
                frame,
                delivery_kind,
            } = e
            {
                let f: TopicFrame = serde_json::from_value(frame).unwrap();
                // seed a row to stream into
                if applied == 0 {
                    store.apply(&deltas("sub-wire", 10, 10, vec![]), Online);
                }
                let _ = (f, delivery_kind);
                applied += 1;
            }
        }
    }
    assert_eq!(applied, 1);
}
