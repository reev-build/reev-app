//! Ports of the reference oracles (zcodeProtocolV4Wire / WireFault / Command / ConnectionScope
//! tests) plus the PH0.4 accept/reject table.
mod common;
use common::*;
use reev_protocol::assembler::*;
use reev_protocol::binary::*;
use reev_protocol::codec::*;
use reev_protocol::command::*;
use reev_protocol::handshake::*;
use reev_protocol::limits::*;
use reev_protocol::wire::{DeliveryKind, WireFrame};
use serde_json::{json, Value};

fn host_caps() -> HostCapabilities {
    HelloMessage::mobile_default_capabilities()
}

// ---- binary ----
#[test]
fn crc32_and_base64_known_vectors() {
    assert_eq!(crc32_hex(b"123456789"), "cbf43926");
    assert_eq!(crc32_hex(b""), "00000000");
    for (i, o) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(base64_encode(i.as_bytes()), o);
        if !o.is_empty() {
            assert_eq!(base64_decode(o).unwrap(), i.as_bytes());
        }
    }
    for bad in ["", "AAA", "A===", "AA=A", "A!AA", "AAAA=A", "AA==AAAA"] {
        assert!(base64_decode(bad).is_none(), "{bad}");
    }
}

// ---- schemas (PH0.4 accept-reject.json: hello + clientHello rows) ----
#[test]
fn hello_client_hello_accept_reject_table() {
    let table = fixture("accept-reject.json");
    let mut n = 0;
    for row in table.as_array().unwrap() {
        let input = &row["input"];
        let accepted = row["accepted"].as_bool().unwrap();
        let got = match row["schema"].as_str().unwrap() {
            "hello" => check_server_hello(input).is_ok(),
            "clientHello" => negotiate_client_hello(input, &host_caps()).is_ok(),
            _ => continue, // row/output display schemas belong to the tool renderer layer
        };
        assert_eq!(got, accepted, "{}: {}", row["schema"], row["label"]);
        n += 1;
    }
    assert_eq!(n, 7);
}

// ---- wire schema fail-closed ----
#[test]
fn wire_schema_rejects_invalid_fragment_metadata() {
    let base = json!({"wireVersion": 3, "kind": "fragment", "deliveryKind": "online", "logicalFrameId": "l", "logicalFrameOrdinal": 1,
        "topic": TOPIC, "subscriptionId": SUB, "fragmentIndex": 2, "fragmentCount": 2, "logicalBytes": 10,
        "checksum": {"algorithm": "crc32", "value": "12345678"}, "dataBase64": "AA=="});
    assert!(WireFrame::from_value(&base).is_err(), "index >= count");
    let mut v = base.clone();
    v["fragmentIndex"] = json!(0);
    v["fragmentCount"] = json!(11);
    assert!(WireFrame::from_value(&v).is_err(), "count > bytes");
    let mut v = base.clone();
    v["fragmentIndex"] = json!(0);
    v["fragmentCount"] = json!(1025);
    v["logicalBytes"] = json!(1025);
    assert!(WireFrame::from_value(&v).is_err(), "count > 1024");
    assert_eq!(
        reassemble_topic_wire_frames(&[v], &valid, None),
        Reassembled::Rejected {
            reason_code: "proto.frameFragmentCountExceeded".into()
        }
    );
    let mut v = base.clone();
    v["fragmentIndex"] = json!(0);
    v["fragmentCount"] = json!(1);
    assert!(WireFrame::from_value(&v).is_ok());
    v["extra"] = json!(1);
    assert!(WireFrame::from_value(&v).is_err(), "unknown key");
    let mut v2 = base.clone();
    v2["wireVersion"] = json!(2);
    v2["fragmentIndex"] = json!(0);
    assert!(WireFrame::from_value(&v2).is_err(), "wire version");
}

// ---- encoder limits ----
#[test]
fn encoder_limits() {
    let opts = |max_asm: Option<usize>, max_phys: Option<usize>| EncodeOptions {
        delivery_kind: DeliveryKind::Online,
        topic: TOPIC.into(),
        subscription_id: SUB.into(),
        logical_frame_id: "l".into(),
        logical_frame_ordinal: 1,
        max_physical_frame_bytes: max_phys,
        max_assembly_bytes: max_asm,
        measure: &cli_bytes,
    };
    let frame = delta_frame(&"encoder-limit".repeat(100));
    assert_eq!(
        encode_topic_wire_frames(&frame, &opts(Some(100), None))
            .unwrap_err()
            .reason_code(),
        "proto.frameAssemblyTooLarge"
    );
    assert_eq!(
        encode_topic_wire_frames(&frame, &opts(None, Some(0)))
            .unwrap_err()
            .reason_code(),
        "proto.invalidLimit.maxPhysicalFrameBytes"
    );
    assert_eq!(
        encode_topic_wire_frames(&frame, &opts(Some(0), None))
            .unwrap_err()
            .reason_code(),
        "proto.invalidLimit.maxAssemblyBytes"
    );
    // physical limit smaller than the envelope itself
    assert_eq!(
        encode_topic_wire_frames(&frame, &opts(None, Some(50)))
            .unwrap_err()
            .reason_code(),
        "proto.frameEnvelopeTooLarge"
    );
    // 16 MiB exact encodes, +1 byte rejected
    let base = serde_json::to_vec(&delta_frame("")).unwrap().len();
    let exact = delta_frame(&"y".repeat(ASSEMBLY_MAX_BYTES - base));
    assert_eq!(
        serde_json::to_vec(&exact).unwrap().len(),
        ASSEMBLY_MAX_BYTES
    );
    let wires = encode_topic_wire_frames(&exact, &opts(None, None));
    assert!(
        wires.is_ok() || wires.unwrap_err().reason_code() == "proto.frameFragmentCountExceeded"
    );
    let over = delta_frame(&"y".repeat(ASSEMBLY_MAX_BYTES - base + 1));
    assert_eq!(
        encode_topic_wire_frames(&over, &opts(None, None))
            .unwrap_err()
            .reason_code(),
        "proto.frameAssemblyTooLarge"
    );
}

#[test]
fn multibyte_split_is_lossless_and_out_of_order_ok() {
    let frame = delta_frame(&"中文🙂边界".repeat(400));
    let wires = encode(&frame, "logical-wire", Some(480));
    assert!(wires.len() > 2);
    let vals: Vec<Value> = wires.iter().map(|w| w.to_value()).collect();
    assert_eq!(
        reassemble_topic_wire_frames(&vals, &valid, None),
        Reassembled::Complete {
            frame: frame.clone(),
            delivery_kind: DeliveryKind::Online
        }
    );
    let mut rev = vals.clone();
    rev.reverse();
    let mut a = Assembler::new(&valid, AssemblerOptions::default());
    let mut out = vec![];
    for w in &rev {
        out.extend(a.accept(w, 0));
    }
    assert_eq!(out.len(), 1);
    assert!(matches!(&out[0], AssemblyEvent::Complete { frame: f, .. } if *f == frame));
}

#[test]
fn oneshot_size_limits() {
    // declared logicalBytes over max
    let f = json!({"wireVersion": 3, "kind": "fragment", "deliveryKind": "online", "logicalFrameId": "o", "logicalFrameOrdinal": 1, "topic": TOPIC, "subscriptionId": SUB,
        "fragmentIndex": 0, "fragmentCount": 1, "logicalBytes": ASSEMBLY_MAX_BYTES + 1, "checksum": {"algorithm": "crc32", "value": "00000000"}, "dataBase64": "AA=="});
    assert_eq!(
        reassemble_topic_wire_frames(&[f], &valid, None),
        Reassembled::Rejected {
            reason_code: "proto.frameAssemblyTooLarge".into()
        }
    );
    // complete frame over a caller limit
    let c = json!({"wireVersion": 3, "kind": "complete", "logicalFrameId": "c", "logicalFrameOrdinal": 1, "topic": TOPIC, "subscriptionId": SUB, "frame": delta_frame(&"x".repeat(200))});
    assert_eq!(
        reassemble_topic_wire_frames(&[c], &valid, Some(100)),
        Reassembled::Rejected {
            reason_code: "proto.frameAssemblyTooLarge".into()
        }
    );
    // cumulative overflow in the first fragment
    let o = json!({"wireVersion": 3, "kind": "fragment", "logicalFrameId": "x", "logicalFrameOrdinal": 1, "topic": TOPIC, "subscriptionId": SUB,
        "fragmentIndex": 0, "fragmentCount": 2, "logicalBytes": 100, "checksum": {"algorithm": "crc32", "value": "00000000"}, "dataBase64": "A".repeat(136)});
    assert_eq!(
        reassemble_topic_wire_frames(&[o], &valid, Some(100)),
        Reassembled::Rejected {
            reason_code: "proto.frameAssemblyTooLarge".into()
        }
    );
}

// ---- wire fault classification ----
#[test]
fn deterministic_content_fault_classification() {
    assert!(is_deterministic_content_fault(Some(
        "proto.frameAssemblyInvalidPayload"
    )));
    for r in [
        "proto.frameAssemblyInvalidJson",
        "proto.frameAssemblyChecksumMismatch",
        "proto.frameAssemblyTimedOut",
        "fault.subscription.recoveryFailed",
    ] {
        assert!(!is_deterministic_content_fault(Some(r)), "{r}");
    }
    assert!(!is_deterministic_content_fault(None));
    assert_ne!(
        SUBSCRIPTION_CONTENT_REJECTED,
        "fault.subscription.recoveryFailed"
    );
}

#[test]
fn schema_rejected_content_yields_invalid_payload_in_both_paths() {
    // The reference incident: a tool card with an extra key. Here: a delta with an unknown path.
    let mut bad = delta_frame("x");
    bad["payload"]["deltas"][0]["path"] = json!("nope");
    let w = json!({"wireVersion": 3, "kind": "complete", "deliveryKind": "online", "logicalFrameId": "b", "logicalFrameOrdinal": 1, "topic": TOPIC, "subscriptionId": SUB, "frame": bad});
    let mut a = Assembler::new(&valid, AssemblerOptions::default());
    match &a.accept(&w, 0)[0] {
        AssemblyEvent::Fault(f) => assert!(is_deterministic_content_fault(Some(&f.reason_code))),
        e => panic!("{e:?}"),
    }
    match reassemble_topic_wire_frames(&[w], &valid, None) {
        Reassembled::Rejected { reason_code } => {
            assert!(is_deterministic_content_fault(Some(&reason_code)))
        }
        e => panic!("{e:?}"),
    }
}

// ---- assembler state machine ----
fn complete(id: &str, ord: u64, kind: &str) -> Value {
    json!({"wireVersion": 3, "kind": "complete", "deliveryKind": kind, "logicalFrameId": id, "logicalFrameOrdinal": ord, "topic": TOPIC, "subscriptionId": SUB, "frame": delta_frame("a")})
}
fn frags(id: &str, ord: u64, kind: &str, text: &str, max: usize) -> Vec<Value> {
    let w = encode(&delta_frame(text), id, Some(max));
    w.iter()
        .map(|w| {
            let mut v = w.to_value();
            v["logicalFrameOrdinal"] = json!(ord);
            v["deliveryKind"] = json!(kind);
            v
        })
        .collect()
}
fn faults(ev: &[AssemblyEvent]) -> Vec<String> {
    ev.iter()
        .filter_map(|e| {
            if let AssemblyEvent::Fault(f) = e {
                Some(f.reason_code.clone())
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn ordinal_tombstones_drop_stale_and_flag_conflicts() {
    let mut a = Assembler::new(&valid, AssemblerOptions::default());
    assert!(matches!(
        a.accept(&complete("l2", 2, "online"), 0)[0],
        AssemblyEvent::Complete { .. }
    ));
    assert!(
        a.accept(&complete("l1", 1, "online"), 0).is_empty(),
        "older ordinal ignored"
    );
    assert!(
        a.accept(&complete("l2", 2, "online"), 0).is_empty(),
        "same id+ordinal is a silent duplicate"
    );
    assert_eq!(
        faults(&a.accept(&complete("other", 2, "online"), 0)),
        ["proto.frameAssemblyOrdinalConflict"]
    );
    assert!(matches!(
        a.accept(&complete("l3", 3, "online"), 0)[0],
        AssemblyEvent::Complete { .. }
    ));
}

#[test]
fn bad_ordinal_and_delivery_kind_are_typed_faults() {
    let mut a = Assembler::new(&valid, AssemblerOptions::default());
    let mut w = complete("l", 1, "online");
    w["logicalFrameOrdinal"] = json!(0);
    assert_eq!(
        faults(&a.accept(&w, 0)),
        ["proto.frameAssemblyMetadataMismatch"]
    );
    let mut w = complete("m", 1, "online");
    w["deliveryKind"] = json!("weird");
    assert_eq!(
        faults(&a.accept(&w, 0)),
        ["proto.frameAssemblyMetadataMismatch"]
    );
    let mut w = complete("n", 2, "online");
    w["extra"] = json!(true);
    assert_eq!(
        faults(&a.accept(&w, 0)),
        ["proto.frameAssemblyMetadataMismatch"]
    );
}

#[test]
fn newer_ordinal_supersedes_incomplete_assembly_and_recovery_suppresses_the_fault() {
    let f1 = frags("l1", 1, "online", &"s".repeat(2000), 700);
    let mut a = Assembler::new(&valid, AssemblerOptions::default());
    assert!(a.accept(&f1[0], 0).is_empty());
    assert_eq!(a.stats().0, 1);
    let out = a.accept(&complete("l2", 2, "online"), 1);
    assert_eq!(faults(&out), ["proto.frameAssemblySuperseded"]);
    assert!(out
        .iter()
        .any(|e| matches!(e, AssemblyEvent::Complete { .. })));
    assert_eq!(a.stats(), (0, 0));
    // with a recovery frame, no superseded fault
    let mut a = Assembler::new(&valid, AssemblerOptions::default());
    a.accept(&f1[0], 0);
    let out = a.accept(&complete("l2", 2, "recovery"), 1);
    assert!(faults(&out).is_empty());
}

#[test]
fn timeout_and_staging_budgets() {
    let f = frags("l1", 1, "online", &"t".repeat(3000), 600);
    let mut a = Assembler::new(
        &valid,
        AssemblerOptions {
            timeout_ms: Some(1000),
            ..Default::default()
        },
    );
    a.accept(&f[0], 100);
    assert_eq!(a.next_expiry_at(), Some(1100));
    assert!(a.expire(1099).is_empty());
    assert_eq!(faults(&a.expire(1100)), ["proto.frameAssemblyTimedOut"]);
    assert_eq!(a.stats(), (0, 0));
    // late fragment of the expired frame is a silent duplicate (tombstone)
    assert!(a.accept(&f[1], 1200).is_empty());
    // concurrency
    let mut a = Assembler::new(
        &valid,
        AssemblerOptions {
            max_concurrent: Some(1),
            ..Default::default()
        },
    );
    a.accept(&f[0], 0);
    let mut other = f[0].clone();
    other["subscriptionId"] = json!("sub-2");
    assert_eq!(
        faults(&a.accept(&other, 0)),
        ["proto.frameAssemblyConcurrentLimit"]
    );
    // staged bytes budget
    let mut a = Assembler::new(
        &valid,
        AssemblerOptions {
            max_staged_bytes: Some(10),
            ..Default::default()
        },
    );
    assert_eq!(
        faults(&a.accept(&f[0], 0)),
        ["proto.frameAssemblyBudgetExceeded"]
    );
}

#[test]
fn conflicting_duplicate_fragment_and_metadata_drift() {
    let f = frags("l1", 1, "online", &"c".repeat(3000), 600);
    let mut a = Assembler::new(&valid, AssemblerOptions::default());
    a.accept(&f[0], 0);
    assert!(a.accept(&f[0], 0).is_empty(), "identical duplicate ignored");
    let mut dup = f[0].clone();
    dup["dataBase64"] = json!(base64_encode(b"different bytes!"));
    assert_eq!(
        faults(&a.accept(&dup, 0)),
        ["proto.frameAssemblyFragmentConflict"]
    );
    assert_eq!(a.stats(), (0, 0));
    let mut a = Assembler::new(&valid, AssemblerOptions::default());
    a.accept(&f[0], 0);
    let mut drift = f[1].clone();
    drift["logicalBytes"] = json!(drift["logicalBytes"].as_u64().unwrap() + 1);
    assert_eq!(
        faults(&a.accept(&drift, 0)),
        ["proto.frameAssemblyMetadataMismatch"]
    );
}

#[test]
fn checksum_utf8_json_and_envelope_mismatch_faults() {
    let run = |logical: &[u8], cks: Option<&str>, topic_ok: bool| {
        let _ = topic_ok;
        let c = cks
            .map(str::to_string)
            .unwrap_or_else(|| crc32_hex(logical));
        let w = json!({"wireVersion": 3, "kind": "fragment", "deliveryKind": "online", "logicalFrameId": "x", "logicalFrameOrdinal": 1, "topic": TOPIC, "subscriptionId": SUB,
            "fragmentIndex": 0, "fragmentCount": 1, "logicalBytes": logical.len(), "checksum": {"algorithm": "crc32", "value": c}, "dataBase64": base64_encode(logical)});
        let mut a = Assembler::new(&valid, AssemblerOptions::default());
        faults(&a.accept(&w, 0))
    };
    assert_eq!(
        run(b"{\"a\":1}", Some("00000000"), true),
        ["proto.frameAssemblyChecksumMismatch"]
    );
    assert_eq!(
        run(&[0xff, 0xfe, 0x7b], None, true),
        ["proto.frameAssemblyInvalidUtf8"]
    );
    assert_eq!(
        run(b"{not json", None, true),
        ["proto.frameAssemblyInvalidJson"]
    );
    assert_eq!(
        run(
            b"{\"topic\":\"conversation/other\",\"subscriptionId\":\"sub-wire\"}",
            None,
            true
        ),
        ["proto.frameAssemblyMetadataMismatch"]
    );
    assert_eq!(
        run(
            b"{\"topic\":\"conversation/session-wire\",\"subscriptionId\":\"sub-wire\"}",
            None,
            true
        ),
        ["proto.frameAssemblyInvalidPayload"]
    );
}

#[test]
fn physical_envelope_over_limit_is_a_fault() {
    let mut a = Assembler::new(
        &valid,
        AssemblerOptions {
            max_physical_frame_bytes: Some(200),
            ..Default::default()
        },
    );
    assert_eq!(
        faults(&a.accept(&complete("l", 1, "online"), 0)),
        ["proto.frameEnvelopeTooLarge"]
    );
}

// ---- handshake / connection scope ----
fn client_hello(v: u32, id: &str) -> Value {
    json!({"kind": "clientHello", "protocolVersion": v, "clientId": id, "clientKind": "mobileApp", "appVersion": "4.0.0"})
}

#[test]
fn handshake_order_and_binding() {
    let mut s = ConnectionScope::new(
        "conn-1".into(),
        ClientMode::WebRemoteReplayable,
        host_caps(),
    );
    assert_eq!(
        s.require_ready().unwrap_err().0,
        "fault.connection.handshakeRequired"
    );
    assert_eq!(
        s.initialize(&client_hello(3, "c1")).unwrap_err().code,
        "fault.connection.helloRequired"
    );
    let hello = s.hello(1_700_000_000_000).unwrap();
    assert_eq!(hello.protocol_version, 3);
    assert_eq!(hello.delivery_profile, DeliveryProfile::Replayable);
    assert!(check_server_hello(&serde_json::to_value(&hello).unwrap()).is_ok());
    assert_eq!(
        s.require_ready().unwrap_err().0,
        "fault.connection.handshakeRequired"
    );
    s.initialize(&client_hello(3, "c1")).unwrap();
    s.require_ready().unwrap();
    s.initialize(&client_hello(3, "c1")).unwrap(); // idempotent for same client
    assert_eq!(
        s.initialize(&client_hello(3, "c2")).unwrap_err().code,
        "fault.connection.clientChanged"
    );
    assert!(s.check_command_client("c1").is_ok());
    assert_eq!(
        s.check_command_client("c2").unwrap_err().0,
        "fault.command.clientMismatch"
    );
}

#[test]
fn version_mismatch_reports_supported_versions() {
    let mut s = ConnectionScope::new("c".into(), ClientMode::WebRemoteReplayable, host_caps());
    s.hello(0).unwrap();
    for v in [1u32, 2, 4, 99] {
        let e = s.initialize(&client_hello(v, "c1")).unwrap_err();
        assert_eq!(e.code, "fault.connection.versionMismatch");
        assert_eq!(e.supported_versions.as_deref(), Some(&[3u32][..]));
        assert_eq!(e.to_error_data()["supportedVersions"], json!([3]));
    }
    // still not ready after failed attempts
    assert!(s.require_ready().is_err());
    // server hello with a different version is rejected client-side with the same code
    let mut h = serde_json::to_value(s.hello(0).unwrap()).unwrap();
    h["protocolVersion"] = json!(4);
    assert_eq!(
        check_server_hello(&h).unwrap_err().code,
        "fault.connection.versionMismatch"
    );
}

#[test]
fn client_capability_declaration_is_one_way() {
    let mut caps = host_caps();
    caps.workflow_run_deltas = None;
    let mut h = client_hello(3, "c1");
    h["capabilities"] = json!({"workflowRunDeltas": true});
    assert_eq!(
        negotiate_client_hello(&h, &caps).unwrap_err().code,
        "fault.connection.invalidHello"
    );
    assert!(negotiate_client_hello(&h, &host_caps()).is_ok());
    let mut h = client_hello(3, "c1");
    h["capabilities"] = json!({"unknownCap": true});
    assert!(
        negotiate_client_hello(&h, &host_caps()).is_err(),
        "strict capabilities"
    );
    let mut h = client_hello(3, "c1");
    h["clientMode"] = json!("mobileRemote");
    assert!(
        negotiate_client_hello(&h, &host_caps()).is_err(),
        "clientMode belongs to the server"
    );
}

#[test]
fn trusted_keys_are_stripped_and_ownership_is_tracked() {
    let mut p = json!({"topic": "conversation/s", "connectionId": "evil", "clientMode": "desktop-continuous", "deliveryProfile": "continuous", "historyFirst": true, "workflowRunDeltas": true, "subscriberScope": "x", "visibility": "foreground"});
    strip_trusted_keys(&mut p);
    assert_eq!(
        p,
        json!({"topic": "conversation/s", "visibility": "foreground"})
    );
    let mut s = ConnectionScope::new("c".into(), ClientMode::WebRemoteReplayable, host_caps());
    s.hello(0).unwrap();
    s.initialize(&client_hello(3, "c1")).unwrap();
    assert!(!s.owns("conversation/a", "sub-1"));
    assert_eq!(s.replace_subscription("conversation/a", "sub-1"), None);
    assert!(s.owns("conversation/a", "sub-1"));
    assert_eq!(
        s.replace_subscription("conversation/a", "sub-2"),
        Some("sub-1".into())
    );
    assert!(!s.owns("conversation/a", "sub-1") && s.owns("conversation/a", "sub-2"));
    s.own("conversation/b", "sub-3");
    let mut closed = s.close();
    closed.sort();
    assert_eq!(closed.len(), 2);
    assert_eq!(s.require_ready().unwrap_err().0, "fault.connection.closed");
    assert!(!s.owns("conversation/b", "sub-3"));
    let long = "x".repeat(257);
    let mut h = HelloMessage::new(long, ClientMode::WebRemoteReplayable, 0, host_caps());
    assert_eq!(
        h.validate().unwrap_err().code,
        "fault.connection.invalidConnectionId"
    );
    h.connection_id = String::new();
    assert!(h.validate().is_err());
}

// ---- commands ----
fn env(t: &str, extra: Value) -> Value {
    let mut v = json!({"commandId": "01890000-0000-7000-8000-000000000001", "clientId": "c1", "sessionId": "s1", "type": t, "payload": {}, "issuedAt": 1700000000000u64});
    for (k, x) in extra.as_object().unwrap() {
        v[k] = x.clone();
    }
    v
}

#[test]
fn command_catalog_and_cas_sets() {
    // 35 reference commands + setSessionPinned/setSessionArchived (REEV extension) + continueTurn
    // (the max_tokens banner's continue action).
    assert_eq!(CommandType::ALL.len(), 38);
    assert_eq!(
        CommandType::ALL
            .iter()
            .filter(|c| c.requires_base_revision())
            .count(),
        15
    );
    assert_eq!(
        CommandType::ALL
            .iter()
            .filter(|c| c.is_row_targeting())
            .count(),
        6
    );
    for c in CommandType::ALL {
        // names round-trip through serde
        let s = serde_json::to_value(c).unwrap();
        assert_eq!(s.as_str().unwrap(), c.as_str());
        assert_eq!(serde_json::from_value::<CommandType>(s).unwrap(), *c);
    }
    assert!(serde_json::from_value::<CommandType>(json!("rm -rf")).is_err());
}

#[test]
fn command_envelope_cas_rules() {
    // plain commands need no CAS
    assert!(parse_command_envelope(&env("sendText", json!({"payload": {"text": "hi"}}))).is_ok());
    assert!(parse_command_envelope(&env("stop", json!({}))).is_ok());
    // createSession may have null sessionId, nothing else may
    assert!(parse_command_envelope(&env("createSession", json!({"sessionId": null}))).is_ok());
    assert!(parse_command_envelope(&env("sendText", json!({"sessionId": null}))).is_err());
    // revision CAS
    assert_eq!(
        parse_command_envelope(&env("switchModelConfig", json!({}))).unwrap_err(),
        CommandError::MissingBaseRevision
    );
    assert!(parse_command_envelope(&env("switchModelConfig", json!({"baseRevision": 7}))).is_ok());
    // row targeting needs epoch + target
    let tgt = json!({"target": {"rowId": 4, "entityId": "e-4"}});
    assert_eq!(
        parse_command_envelope(&env(
            "retryTurn",
            json!({"baseRevision": 7, "payload": tgt})
        ))
        .unwrap_err(),
        CommandError::MissingBaseLogEpoch
    );
    assert_eq!(
        parse_command_envelope(&env(
            "retryTurn",
            json!({"baseRevision": 7, "baseLogEpoch": "e1", "payload": {}})
        ))
        .unwrap_err(),
        CommandError::MissingTarget
    );
    let ok = parse_command_envelope(&env(
        "retryTurn",
        json!({"baseRevision": 7, "baseLogEpoch": "e1", "payload": tgt}),
    ))
    .unwrap();
    assert_eq!(ok.kind, CommandType::RetryTurn);
    // setHighspeedMetrics is row-targeting but not revision-checked
    assert!(parse_command_envelope(&env(
        "setHighspeedMetrics",
        json!({"baseLogEpoch": "e1", "payload": tgt})
    ))
    .is_ok());
    // strict envelope
    assert!(parse_command_envelope(&env("stop", json!({"surprise": 1}))).is_err());
    assert!(parse_command_envelope(&env("stop", json!({"clientId": ""}))).is_err());
}

#[test]
fn command_ack_shape_and_semantics() {
    let ack: CommandAck = serde_json::from_value(json!({"commandId": "c", "status": "stale", "reasonCode": "proto.staleRevision", "revisionAtDecision": 9})).unwrap();
    assert!(ack.needs_refresh() && !ack.is_admitted());
    for (s, adm) in [
        ("accepted", true),
        ("duplicate", true),
        ("rejected", false),
        ("noop", false),
        ("failed", false),
    ] {
        let a: CommandAck =
            serde_json::from_value(json!({"commandId": "c", "status": s, "revisionAtDecision": 1}))
                .unwrap();
        assert_eq!(a.is_admitted(), adm, "{s}");
    }
    assert!(serde_json::from_value::<CommandAck>(
        json!({"commandId": "c", "status": "maybe", "revisionAtDecision": 1})
    )
    .is_err());
    // roundtrip omits absent optionals
    let a: CommandAck = serde_json::from_value(
        json!({"commandId": "c", "status": "accepted", "revisionAtDecision": 1}),
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(&a).unwrap(),
        json!({"commandId": "c", "status": "accepted", "revisionAtDecision": 1})
    );
}
