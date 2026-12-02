use std::collections::BTreeMap;

use reev_services::bots_channel_reply::*;
use reev_services::bots_types::{ChannelContentPart, MentionPart, TextPart};

fn mention(ref_id: &str, name: &str, target: &str, entity: &str) -> ChannelContentPart {
    ChannelContentPart::Mention(MentionPart {
        ref_id: ref_id.into(),
        name: name.into(),
        channel: "feishu".into(),
        target_id: target.into(),
        id_type: "open_id".into(),
        entity_type: entity.into(),
    })
}

fn text(t: &str) -> ChannelReplyPart {
    ChannelReplyPart::Text { text: t.into() }
}

#[test]
fn content_text_and_schema_validation() {
    let parts = vec![
        ChannelContentPart::Text(TextPart { text: "hi ".into() }),
        mention("r1", "Ann", "ou_ann", "user"),
    ];
    assert_eq!(channel_content_text(&parts), "hi @Ann");

    // request validate: min/max bounds
    let mut req = ChannelReplyRequest {
        task_id: "t1".into(), input_id: "i1".into(), authorization_id: None,
        tool_call_id: "tc1".into(), parts: vec![text("hello")],
    };
    assert!(req.validate().is_ok());
    req.parts = vec![];
    assert!(req.validate().is_err());
    req.parts = vec![ChannelReplyPart::Text { text: "x".repeat(2001) }];
    assert!(req.validate().is_err());
    req.task_id = String::new();
    req.parts = vec![text("ok")];
    assert!(req.validate().is_err());

    // host request: workspacePath required, trace non-empty fields
    let host = ChannelReplyHostRequest {
        task_id: "t1".into(), input_id: "i1".into(), authorization_id: Some("a".into()),
        tool_call_id: "tc1".into(), parts: vec![text("hello")], trace: None,
        workspace_path: "/w".into(), workspace_identity: None, remote_session_id: None,
    };
    assert!(host.validate().is_ok());
    let mut bad = host.clone();
    bad.workspace_path = String::new();
    assert!(bad.validate().is_err());
    let mut bad_trace = host.clone();
    bad_trace.trace = Some(ZcodeProtocolTrace { trace_id: Some(String::new()), parent_id: None, span_id: None, traceparent: None });
    assert!(bad_trace.validate().is_err());

    // clarification validate
    let clar = ChannelMentionClarification::new(vec![ChannelMentionUnresolved {
        name: "Bob".into(), reason: "not_found".into(), candidates: vec![], truncated: false,
    }]);
    assert!(clar.validate().is_ok());
    assert_eq!(clar.status, "needs_clarification");
    let delivery = ChannelDeliveryResult { status: "sent".into(), delivery_id: "d1".into(), provider_message_id: None, error: None };
    assert!(delivery.validate().is_ok());
    let bad_delivery = ChannelDeliveryResult { status: "maybe".into(), ..delivery.clone() };
    assert!(bad_delivery.validate().is_err());
}

#[test]
fn resolve_reply_parts_trusted_refs_only() {
    let trusted = vec![mention("r1", "Ann", "ou_ann", "user")];
    // text + known ref
    let out = resolve_channel_reply_parts(
        &[text("ping "), ChannelReplyPart::Mention { ref_id: "r1".into() }],
        &trusted,
    )
    .unwrap();
    assert_eq!(channel_content_text(&out), "ping @Ann");
    // unknown ref
    assert_eq!(
        resolve_channel_reply_parts(&[ChannelReplyPart::Mention { ref_id: "nope".into() }], &trusted).unwrap_err(),
        "Unknown channel mention reference"
    );
    // mentionName never resolves here
    assert_eq!(
        resolve_channel_reply_parts(&[ChannelReplyPart::MentionName { name: "Ann".into(), candidate_ref: None }], &trusted).unwrap_err(),
        "Channel mention name must be resolved by Host"
    );
    // conflicting refIds in the source
    let conflict = vec![mention("r1", "Ann", "ou_ann", "user"), mention("r1", "Ann2", "ou_ann2", "user")];
    assert_eq!(
        resolve_channel_reply_parts(&[ChannelReplyPart::Mention { ref_id: "r1".into() }], &conflict).unwrap_err(),
        "Conflicting channel mention reference"
    );
    // empty resolved text
    assert_eq!(
        resolve_channel_reply_parts(&[text("   ")], &trusted).unwrap_err(),
        "Channel reply must contain 1–2000 characters"
    );
}

#[test]
fn mention_names_exact_single_and_ambiguous() {
    let mut members = BTreeMap::new();
    members.insert("ou_bob".to_string(), "Bob".to_string());
    members.insert("ou_bobby".to_string(), "Bobby".to_string());
    members.insert("ou_bad id".to_string(), "Skip Me".to_string()); // fails schema, never a candidate
    let trusted: Vec<ChannelContentPart> = vec![];

    // exact single match wins over the substring sibling
    let r = resolve_channel_mention_names(
        &[ChannelReplyPart::MentionName { name: "bob".into(), candidate_ref: None }],
        &trusted,
        Some(&members),
        "scope-1",
        "feishu",
        &[],
    )
    .unwrap();
    match r {
        ChannelMentionResolution::Parts(parts) => {
            let m = match &parts[0] { ChannelContentPart::Mention(m) => m, _ => panic!("mention") };
            assert_eq!(m.target_id, "ou_bob");
            assert!(m.ref_id.starts_with("name:"));
        }
        other => panic!("expected parts, got {other:?}"),
    }

    // ambiguous substring match collects candidates, never picks one
    let r2 = resolve_channel_mention_names(
        &[ChannelReplyPart::MentionName { name: "bo".into(), candidate_ref: None }],
        &trusted, Some(&members), "scope-1", "feishu", &[],
    )
    .unwrap();
    match r2 {
        ChannelMentionResolution::Clarification(c) => {
            assert_eq!(c.unresolved.len(), 1);
            assert_eq!(c.unresolved[0].reason, "ambiguous");
            assert_eq!(c.unresolved[0].candidates.len(), 2);
            assert!(c.unresolved[0].candidates[0].label.contains("…"));
            assert!(!c.unresolved[0].truncated);
        }
        other => panic!("expected clarification, got {other:?}"),
    }

    // fullwidth name normalizes to ASCII
    let mut wide = BTreeMap::new();
    wide.insert("ou_k".to_string(), "Ｋｅｎ".to_string()); // Ｋｅｎ fullwidth
    let r3 = resolve_channel_mention_names(
        &[ChannelReplyPart::MentionName { name: "ken".into(), candidate_ref: None }],
        &trusted, Some(&wide), "s", "feishu", &[],
    )
    .unwrap();
    assert!(matches!(r3, ChannelMentionResolution::Parts(_)));
}

#[test]
fn mention_names_unavailable_not_found_and_selection() {
    let trusted = vec![mention("r1", "Trusted Bot", "ou_bot", "bot")];
    let mut members = BTreeMap::new();
    members.insert("ou_bob".to_string(), "Bob".to_string());

    // directory lookup failed -> unavailable, no candidates
    let r = resolve_channel_mention_names(
        &[ChannelReplyPart::MentionName { name: "bob".into(), candidate_ref: None }],
        &trusted, None, "s", "feishu", &[],
    )
    .unwrap();
    match r {
        ChannelMentionResolution::Clarification(c) => {
            assert_eq!(c.unresolved[0].reason, "unavailable");
            assert!(c.unresolved[0].candidates.is_empty());
        }
        other => panic!("expected clarification, got {other:?}"),
    }

    // no match -> not_found
    let r2 = resolve_channel_mention_names(
        &[ChannelReplyPart::MentionName { name: "zzz".into(), candidate_ref: None }],
        &trusted, Some(&members), "s", "feishu", &[],
    )
    .unwrap();
    assert!(matches!(
        r2,
        ChannelMentionResolution::Clarification(ref c) if c.unresolved[0].reason == "not_found"
    ));

    // candidate_ref round-trip: resolve from a clarification's ref
    let first = resolve_channel_mention_names(
        &[ChannelReplyPart::MentionName { name: "bob".into(), candidate_ref: None }],
        &trusted, Some(&members), "s", "feishu", &[],
    )
    .unwrap();
    let ChannelMentionResolution::Parts(parts) = first else { panic!("single member auto-resolves") };
    let selected_ref = match &parts[0] { ChannelContentPart::Mention(m) => m.ref_id.clone(), _ => panic!() };
    let r3 = resolve_channel_mention_names(
        &[ChannelReplyPart::MentionName { name: "bob".into(), candidate_ref: Some(selected_ref.clone()) }],
        &trusted, Some(&members), "s", "feishu", &[],
    )
    .unwrap();
    assert!(matches!(r3, ChannelMentionResolution::Parts(_)));
    // a stale ref from another scope expires
    let r4 = resolve_channel_mention_names(
        &[ChannelReplyPart::MentionName { name: "bob".into(), candidate_ref: Some(selected_ref) }],
        &trusted, Some(&members), "other-scope", "feishu", &[],
    )
    .unwrap();
    assert!(matches!(
        r4,
        ChannelMentionResolution::Clarification(ref c) if c.unresolved[0].reason == "selection_expired"
    ));

    // text and trusted mentions pass through alongside resolution
    let mixed = resolve_channel_mention_names(
        &[text("hi "), ChannelReplyPart::Mention { ref_id: "r1".into() }, ChannelReplyPart::MentionName { name: "bob".into(), candidate_ref: None }],
        &trusted, Some(&members), "s", "feishu", &[],
    )
    .unwrap();
    let ChannelMentionResolution::Parts(parts) = mixed else { panic!("parts") };
    assert_eq!(parts.len(), 3);

    // trusted bot nodes participate when members exist
    let bot_hit = resolve_channel_mention_names(
        &[ChannelReplyPart::MentionName { name: "Trusted Bot".into(), candidate_ref: None }],
        &trusted, Some(&members), "s", "feishu", &[],
    )
    .unwrap();
    assert!(matches!(bot_hit, ChannelMentionResolution::Parts(_)));
}
