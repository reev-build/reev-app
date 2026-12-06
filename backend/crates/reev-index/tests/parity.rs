use reev_index::*;
use serde_json::json;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

fn facts(id: &str) -> ConversationFacts {
    ConversationFacts {
        session_id: id.into(),
        title: String::new(),
        title_source: TitleSource::Default,
        phase: SessionPhase::Draft,
        session_ended: false,
        has_background_work: false,
        workflow_activity: None,
        pending: vec![],
        goal_status: None,
        change_summary: None,
        last_assistant_text: None,
    }
}
fn clock() -> impl FnMut() -> i64 + Send + 'static {
    let c = Arc::new(AtomicI64::new(1000));
    move || c.fetch_add(1, Ordering::SeqCst) + 1
}
fn seed_summary() -> SessionSummary {
    SessionSummary {
        session_id: "s1".into(),
        workspace_id: "ws-1".into(),
        parent_session_id: None,
        title: "项目分析与优化".into(),
        title_source: None,
        last_outcome: None,
        phase: SessionPhase::CompletedSuccess,
        session_ended: true,
        has_background_work: false,
        workflow_activity: None,
        pending_interaction: None,
        pending_interaction_summary: None,
        goal_status: None,
        change_summary: None,
        last_activity_at: 100.into(),
        last_assistant_preview: Some("旧预览".into()),
        created_at: 10.into(),
        pinned: false,
        archived: false,
        session_file_path: None,
        event_log_path: None,
    }
}

#[test]
fn derive_fields_and_preview_cap() {
    let mut f = facts("s1");
    f.title = "T".into();
    f.phase = SessionPhase::Running;
    f.has_background_work = true;
    f.goal_status = Some(GoalStatus::Active);
    f.last_assistant_text = Some("x".repeat(300));
    let s = derive_session_summary(&f, "ws-1", &SummaryExtra::new(1, 2));
    assert_eq!(s.last_assistant_preview.as_ref().unwrap().len(), 120);
    assert!(s.has_background_work);
    assert_eq!(s.goal_status, Some(GoalStatus::Active));
    // blank assistant text gives no preview
    f.last_assistant_text = Some("   \n ".into());
    assert!(derive_session_summary(&f, "ws-1", &SummaryExtra::new(1, 2)).last_assistant_preview.is_none());
    // UTF-16 cap: 'a' * 119 + astral char (2 units) would be 121 units -> the pair is dropped
    f.last_assistant_text = Some(format!("{}😀", "a".repeat(119)));
    assert_eq!(derive_session_summary(&f, "ws-1", &SummaryExtra::new(1, 2)).last_assistant_preview.unwrap().len(), 119);
}

#[test]
fn pending_interaction_only_kind_count_and_hook_review_excluded() {
    let mut f = facts("s1");
    f.pending = vec![
        PendingFact { interaction_id: "h".into(), kind: PendingKind::WorkspaceHookReview, tool_name: None, has_payload: true, auto_resolution: None },
        PendingFact { interaction_id: "p1".into(), kind: PendingKind::Permission, tool_name: Some("Bash".into()), has_payload: true, auto_resolution: None },
        PendingFact { interaction_id: "u1".into(), kind: PendingKind::UserInput, tool_name: Some("AskUserQuestion".into()), has_payload: true, auto_resolution: None },
    ];
    let s = derive_session_summary(&f, "ws-1", &SummaryExtra::new(1, 2));
    let head = s.pending_interaction.unwrap();
    assert_eq!(head.interaction_id, "p1");
    assert_eq!(head.tool_name.as_deref(), Some("Bash"));
    assert_eq!(s.pending_interaction_summary, Some(PendingInteractionSummary { permission_count: 1, user_input_count: 1 }));
    // hook-review alone: no badge, no summary
    f.pending.truncate(1);
    let s = derive_session_summary(&f, "ws-1", &SummaryExtra::new(1, 2));
    assert!(s.pending_interaction.is_none() && s.pending_interaction_summary.is_none());
    // trimmed snapshot (no payload): no head, counts still present
    f.pending = vec![PendingFact { interaction_id: "p".into(), kind: PendingKind::Permission, tool_name: None, has_payload: false, auto_resolution: None }];
    let s = derive_session_summary(&f, "ws-1", &SummaryExtra::new(1, 2));
    assert!(s.pending_interaction.is_none());
    assert_eq!(s.pending_interaction_summary.unwrap().permission_count, 1);
}

#[test]
fn index_upsert_conflation_and_remove() {
    let mut idx = SessionsIndexProjection::new("ws-1", "list-epoch-1");
    let f = facts("s1");
    assert_eq!(idx.upsert_from_conversation(&f, &SummaryExtra::new(1, 2)).len(), 1);
    assert_eq!(idx.upsert_from_conversation(&f, &SummaryExtra::new(1, 2)).len(), 0);
    assert_eq!(idx.upsert_from_conversation(&f, &SummaryExtra::new(1, 3)).len(), 1);
    assert_eq!(idx.get_snapshot().sessions.iter().map(|s| s.session_id.as_str()).collect::<Vec<_>>(), ["s1"]);
    assert_eq!(idx.remove("s1").len(), 1);
    assert_eq!(idx.remove("s1").len(), 0);
    assert!(idx.get_snapshot().sessions.is_empty());
}

#[test]
fn stored_to_live_downgrade_defence() {
    let mut idx = SessionsIndexProjection::new("ws-1", "e");
    idx.seed(seed_summary());
    let merged = {
        idx.upsert_from_conversation(&facts("s1"), &SummaryExtra::new(9999, 9999));
        idx.get_snapshot().sessions.remove(0)
    };
    assert_eq!(merged.title, "项目分析与优化");
    assert_eq!(merged.created_at, 10.into());
    assert_eq!(merged.last_assistant_preview.as_deref(), Some("旧预览"));
    assert_eq!(merged.phase, SessionPhase::CompletedSuccess);
    assert!(merged.session_ended);
}

#[test]
fn cold_draft_window_equal_to_baseline_yields_zero_delta() {
    let mut idx = SessionsIndexProjection::new("ws-1", "e");
    idx.seed(seed_summary());
    // seed has titleSource absent; the cold projection reports "default": the defence keeps "absent"
    assert!(idx.upsert_from_conversation(&facts("s1"), &SummaryExtra::new(10, 100)).is_empty());
}

#[test]
fn custom_title_not_downgraded_to_generated() {
    let mut idx = SessionsIndexProjection::new("ws-1", "e");
    let mut s = seed_summary();
    s.title = "我的标题".into();
    s.title_source = Some(TitleSource::Custom);
    idx.seed(s);
    let mut f = facts("s1");
    f.title = "auto".into();
    f.title_source = TitleSource::Generated;
    f.phase = SessionPhase::CompletedSuccess;
    idx.upsert_from_conversation(&f, &SummaryExtra::new(10, 100));
    let got = idx.get_snapshot().sessions.remove(0);
    assert_eq!((got.title.as_str(), got.title_source), ("我的标题", Some(TitleSource::Custom)));
}

#[test]
fn fork_parent_passthrough_and_snapshot_unordered_aggregate() {
    let mut x = SummaryExtra::new(1, 2);
    x.parent_session_id = Some("parent".into());
    assert_eq!(derive_session_summary(&facts("child"), "ws-1", &x).parent_session_id.as_deref(), Some("parent"));
    let mut idx = SessionsIndexProjection::new("ws-1", "e");
    for id in ["a", "b", "c"] {
        idx.upsert_from_conversation(&facts(id), &SummaryExtra::new(1, 2));
    }
    let snap = idx.get_snapshot();
    assert_eq!(snap.sessions.len(), 3);
    let back: SessionsIndexSnapshot = serde_json::from_value(serde_json::to_value(&snap).unwrap()).unwrap();
    assert_eq!(back, snap);
}

#[test]
fn publisher_subscribe_snapshot_frame_valid() {
    let mut p = SessionsIndexPublisher::new("ws-1", "epoch-1", clock());
    p.ingest_conversation(&facts("a"), &SummaryExtra::new(1, 2));
    let r = p.subscribe("conn-1", None);
    assert_eq!(r.mode, SubscribeMode::Snapshot);
    let f = r.frame().unwrap();
    assert!(matches!(f.payload, FramePayload::Snapshot { .. }));
    assert_eq!(f.from_seq, 0);
    f.validate().unwrap();
    assert_eq!(r.reservation.as_ref().unwrap().delivery_kind, DeliveryKind::Initial);
}

#[test]
fn publisher_ingest_then_flush_delta_frame() {
    let mut p = SessionsIndexPublisher::new("ws-1", "epoch-1", clock());
    let r = p.subscribe("conn-1", None);
    let base = r.frame().unwrap().to_seq;
    assert!(p.ingest_conversation(&facts("a"), &SummaryExtra::new(1, 2)));
    let f = p.flush(&r.subscription_id).unwrap();
    assert_eq!((f.from_seq, f.to_seq), (base, p.seq()));
    match &f.payload {
        FramePayload::Deltas { deltas } => assert!(matches!(deltas[0], SessionsIndexDelta::Upserted { .. })),
        _ => panic!("expected deltas"),
    }
    assert!(p.flush(&r.subscription_id).is_none());
}

#[test]
fn publisher_idempotent_ingest_and_resume_at_head() {
    let mut p = SessionsIndexPublisher::new("ws-1", "epoch-1", clock());
    p.ingest_conversation(&facts("a"), &SummaryExtra::new(1, 2));
    assert!(!p.ingest_conversation(&facts("a"), &SummaryExtra::new(1, 2)));
    let r = p.subscribe("conn-1", Some(&Base { log_epoch: "epoch-1".into(), seq: p.seq() }));
    assert_eq!(r.mode, SubscribeMode::Resume);
    assert!(r.frame().is_none());
}

#[test]
fn publisher_remove_session_delta() {
    let mut p = SessionsIndexPublisher::new("ws-1", "epoch-1", clock());
    p.ingest_conversation(&facts("a"), &SummaryExtra::new(1, 2));
    let r = p.subscribe("conn-1", None);
    assert!(p.remove_session("a"));
    match p.flush(&r.subscription_id).unwrap().payload {
        FramePayload::Deltas { deltas } => assert_eq!(deltas[0], SessionsIndexDelta::Removed { session_id: "a".into() }),
        _ => panic!(),
    }
}

#[test]
fn publisher_foreign_epoch_snapshot_and_resubscribe_replaces_generation() {
    let mut p = SessionsIndexPublisher::new("ws-1", "epoch-1", clock());
    p.ingest_conversation(&facts("a"), &SummaryExtra::new(1, 2));
    let stale = p.subscribe("conn-1", Some(&Base { log_epoch: "other-epoch".into(), seq: 1 }));
    assert_eq!(stale.mode, SubscribeMode::Snapshot);
    let replaced = p.subscribe("conn-1", None);
    assert_ne!(replaced.subscription_id, stale.subscription_id);
    assert_eq!(p.subscription_ids(), vec![replaced.subscription_id.clone()]);
    assert!(!p.has_subscription(&stale.subscription_id, None));
}

#[test]
fn publisher_overflow_of_replay_buffer_degrades_to_snapshot() {
    let mut p = SessionsIndexPublisher::new("ws-1", "e", clock());
    let r = p.subscribe("c", None);
    for i in 0..600 {
        p.ingest_conversation(&facts(&format!("s{i}")), &SummaryExtra::new(1, 2));
    }
    // 600 deltas queued, buffer keeps 512 -> flush must send a snapshot, not a gappy delta
    let f = p.flush(&r.subscription_id).unwrap();
    match f.payload {
        FramePayload::Snapshot { snapshot } => assert_eq!(snapshot.sessions.len(), 600),
        _ => panic!("expected snapshot fallback"),
    }
    assert_eq!((f.from_seq, f.to_seq), (0, 600));
    // resume from a seq older than the buffer: snapshot too
    let r2 = p.subscribe("c2", Some(&Base { log_epoch: "e".into(), seq: 5 }));
    assert_eq!(r2.mode, SubscribeMode::Snapshot);
}

#[test]
fn saturated_subscriber_does_not_block_other_and_drains_only_itself() {
    let mut p = SessionsIndexPublisher::new("ws-1", "e", clock());
    p.ingest_conversation(&facts("live-1"), &SummaryExtra::new(1, 2));
    let desktop = p.subscribe("desktop", None);
    let mobile = p.subscribe_reserved("mobile", None); // frame reserved, never committed (saturated)
    let mut t = facts("live-1");
    t.title = "changed".into();
    p.ingest_conversation(&t, &SummaryExtra::new(1, 3));
    assert!(p.flush(&desktop.subscription_id).is_some());
    // in-flight reservation of mobile is returned again, never a newer frame on top
    let pending = p.reserve_flush(&mobile.subscription_id).unwrap();
    assert_eq!(pending.logical_frame_id, mobile.reservation.as_ref().unwrap().logical_frame_id);
    assert!(p.commit(&pending));
    assert!(p.commit(&pending), "commit is idempotent");
    // drained: the next flush carries the missed change
    let f = p.flush(&mobile.subscription_id).unwrap();
    assert!(matches!(f.payload, FramePayload::Deltas { .. }));
}

#[test]
fn rollback_restores_previous_subscription_and_stale_rollback_is_rejected() {
    let mut p = SessionsIndexPublisher::new("ws-1", "e", clock());
    let first = p.subscribe("c", None);
    let second = p.subscribe_reserved("c", None);
    assert_eq!(p.subscription_ids(), vec![second.subscription_id.clone()]);
    assert!(p.rollback(&second));
    assert_eq!(p.subscription_ids(), vec![first.subscription_id.clone()]);
    assert!(!p.rollback(&second), "second rollback is a no-op");
    // after commit rollback is invalid
    let third = p.subscribe("c", None);
    assert!(!p.rollback(&third));
    // fresh connection: rollback removes the subscription entirely
    let fresh = p.subscribe_reserved("d", None);
    assert!(p.rollback(&fresh));
    assert!(!p.has_subscription(&fresh.subscription_id, None));
}

#[test]
fn resync_resume_empty_and_snapshot_force_and_rollback() {
    let mut p = SessionsIndexPublisher::new("ws-1", "e", clock());
    p.ingest_conversation(&facts("a"), &SummaryExtra::new(1, 2));
    let r = p.subscribe("c", None);
    let head = Base { log_epoch: "e".into(), seq: p.seq() };
    let res = p.resync_reserved(&r.subscription_id, Some(&head), false).unwrap();
    assert_eq!(res.mode, SubscribeMode::Resume);
    let fr = res.frame().unwrap();
    assert_eq!((fr.from_seq, fr.to_seq), (head.seq, head.seq));
    assert!(matches!(&fr.payload, FramePayload::Deltas { deltas } if deltas.is_empty()));
    assert_eq!(res.reservation.as_ref().unwrap().delivery_kind, DeliveryKind::Recovery);
    assert!(p.rollback(&res));
    let forced = p.resync_reserved(&r.subscription_id, Some(&head), true).unwrap();
    assert_eq!(forced.mode, SubscribeMode::Snapshot);
    assert!(p.resync_reserved("missing", None, false).is_none());
}

#[test]
fn unsubscribe_checks_owner_connection() {
    let mut p = SessionsIndexPublisher::new("ws-1", "e", clock());
    let r = p.subscribe("c", None);
    p.unsubscribe(&r.subscription_id, Some("other"));
    assert!(p.has_subscribers());
    p.unsubscribe(&r.subscription_id, Some("c"));
    assert!(!p.has_subscribers());
}

#[test]
fn wire_json_shape_is_byte_compatible() {
    let mut p = SessionsIndexPublisher::new("ws-1", "epoch-1", || 1000);
    let mut f = facts("a");
    f.title = "T".into();
    f.title_source = TitleSource::Generated;
    f.phase = SessionPhase::CompletedSuccess;
    f.session_ended = true;
    p.ingest_conversation(&f, &SummaryExtra::new(1, 2));
    let fr = p.subscribe("c", None).frame().unwrap().clone();
    assert_eq!(
        serde_json::to_value(&fr).unwrap(),
        json!({"topic":"sessions-index/ws-1","subscriptionId":"six-epoch-1-1","fromSeq":0,"toSeq":1,"sentAt":1000,
          "payload":{"kind":"snapshot","snapshot":{"protocolVersion":1,"workspaceId":"ws-1","logEpoch":"epoch-1","sessions":[
            {"sessionId":"a","workspaceId":"ws-1","title":"T","titleSource":"generated","phase":"completedSuccess",
             "sessionEnded":true,"hasBackgroundWork":false,"lastActivityAt":2,"createdAt":1}]}}})
    );
    // textual: integers stay integers, absent optionals are absent
    let text = serde_json::to_string(&fr).unwrap();
    assert!(text.contains("\"sentAt\":1000,") && text.contains("\"lastActivityAt\":2,") && !text.contains("null"));
    // delta op tags
    let d = serde_json::to_value(SessionsIndexDelta::Removed { session_id: "x".into() }).unwrap();
    assert_eq!(d, json!({"op":"session.removed","sessionId":"x"}));
    // roundtrip with unknown keys ignored (zod strips)
    let mut v = serde_json::to_value(&fr).unwrap();
    v["extra"] = json!(1);
    assert_eq!(serde_json::from_value::<SessionsIndexTopicFrame>(v).unwrap(), fr);
}

#[test]
fn topic_parse_and_reconcile_strictness() {
    assert_eq!(sessions_index_topic("w"), "sessions-index/w");
    assert_eq!(parse_sessions_index_topic("sessions-index/w"), Some("w"));
    assert_eq!(parse_sessions_index_topic("sessions-index/"), None);
    assert_eq!(parse_sessions_index_topic("conversation/x"), None);
    assert!(serde_json::from_value::<ReconcileParams>(json!({"workspaceId":"w","sessionIds":["a"],"x":1})).is_err());
    let ok: ReconcileParams = serde_json::from_value(json!({"workspaceId":"w","sessionIds":["a"]})).unwrap();
    ok.validate().unwrap();
    assert!(ReconcileParams { workspace_id: "w".into(), session_ids: vec!["a".into(); 257] }.validate().is_err());
    assert!(ReconcileParams { workspace_id: "".into(), session_ids: vec![] }.validate().is_err());
    let res: ReconcileResult = serde_json::from_value(json!({"sessions":[
        {"sessionId":"a","exists":false,"deleted":false},
        {"sessionId":"b","exists":true,"deleted":false,"title":"t","titleSource":"custom","createdAt":1,"updatedAt":2}]})).unwrap();
    assert!(matches!(res.sessions[0], ReconcileEntry::Missing(_)) && matches!(res.sessions[1], ReconcileEntry::Existing(_)));
}

#[test]
fn throttle_leading_trailing_windows() {
    let mut t = FanoutThrottle::default();
    let mut published = 0;
    let mut now = 0u64;
    // 6 progress events 10ms apart: only the first publishes immediately
    for _ in 0..6 {
        if t.request("s", now) {
            published += 1;
        }
        now += 10;
    }
    assert_eq!(published, 1);
    assert!(t.poll(now).is_empty(), "window not elapsed");
    now = 250;
    assert_eq!(t.poll(now), vec!["s"]); // trailing
    // window renewed: next burst yields only one trailing frame
    for _ in 0..6 {
        assert!(!t.request("s", now));
        now += 10;
    }
    now = 500;
    assert_eq!(t.poll(now), vec!["s"]);
    // quiet window closes; next request is leading again
    now = 750;
    assert!(t.poll(now).is_empty());
    assert!(t.next_deadline().is_none());
    assert!(t.request("s", now));
}

#[test]
fn throttle_immediate_publish_satisfies_pending_and_clear_drops_timers() {
    let mut t = FanoutThrottle::default();
    assert!(t.request("s", 0));
    assert!(!t.request("s", 10));
    t.note_published("s"); // a non-progress publish carried the merged progress
    assert!(t.poll(250).is_empty(), "no empty trailing frame");
    assert!(t.next_deadline().is_none());
    assert!(t.request("s", 300));
    assert!(!t.request("s", 310));
    t.clear();
    assert!(t.next_deadline().is_none() && t.poll(10_000).is_empty());
    assert!(t.request("a", 0) && t.request("b", 0));
    t.clear_session("a");
    assert_eq!(t.next_deadline(), Some(250));
}

#[test]
fn registry_dispose_blocks_writes() {
    let mut r = PublisherRegistry::default();
    r.set("w", SessionsIndexPublisher::new("w", "e", || 0)).unwrap();
    assert!(r.contains("w") && r.keys() == ["w"]);
    r.dispose();
    assert_eq!(r.set("x", SessionsIndexPublisher::new("x", "e", || 0)), Err("fault.gateway.disposed"));
    assert!(!r.contains("w"));
}

#[test]
fn pinned_archived_serialize_only_when_true() {
    let mut s = seed_summary();
    let v = serde_json::to_value(&s).unwrap();
    assert!(v.get("pinned").is_none() && v.get("archived").is_none());
    s.pinned = true;
    s.archived = true;
    let v = serde_json::to_value(&s).unwrap();
    assert_eq!(v["pinned"], true);
    assert_eq!(v["archived"], true);
    let back: SessionSummary = serde_json::from_value(v).unwrap();
    assert!(back.pinned && back.archived);
}

/// The key a client reads is `changeSummary`, and the numbers are the recorder's: this is the wire object,
/// not a Dart-side name.
#[test]
fn the_summary_carries_change_summary_on_the_wire() {
    let mut f = facts("s1");
    f.change_summary = Some(ChangeSummary {
        file_count: 2,
        added: 7,
        removed: 3,
        files: vec![json!({"path": "a.rs", "added": 7, "removed": 3})],
        over_cap: vec![json!({"path": "big.bin", "size": 10485761})],
    });
    let mut idx = SessionsIndexProjection::new("ws-1", "e1");
    idx.upsert_from_conversation(&f, &SummaryExtra::new(1, 2));
    let v = serde_json::to_value(&idx.get_snapshot()).unwrap();
    let find = |v: &serde_json::Value, id: &str| v["sessions"].as_array().unwrap().iter().find(|s| s["sessionId"] == json!(id)).cloned();
    let s = find(&v, "s1").expect("s1 in the snapshot");
    assert_eq!(s["changeSummary"]["fileCount"], json!(2));
    assert_eq!(s["changeSummary"]["added"], json!(7));
    assert_eq!(s["changeSummary"]["removed"], json!(3));
    assert_eq!(s["changeSummary"]["overCap"][0]["size"], json!(10485761u64));
    // A session with no edits carries no key at all: absent, not a zero summary.
    let mut f2 = facts("s2");
    f2.change_summary = None;
    idx.upsert_from_conversation(&f2, &SummaryExtra::new(1, 3));
    let v2 = serde_json::to_value(&idx.get_snapshot()).unwrap();
    let s2 = find(&v2, "s2").expect("s2 in the snapshot");
    assert!(s2.get("changeSummary").is_none());
}
