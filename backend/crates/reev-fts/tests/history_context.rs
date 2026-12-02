//! Engine-facing history context: recency tail + retrieved history, deduped, byte-budgeted.
use reev_fts::*;

fn build() -> FtsIndex {
    let mut ix = FtsIndex::open_in_memory().unwrap();
    ix.upsert_session(&SessionRec { session_id: "s1".into(), title: "current".into(), project: None, updated_at: 200 }).unwrap();
    ix.upsert_session(&SessionRec { session_id: "s0".into(), title: "older".into(), project: None, updated_at: 100 }).unwrap();
    // older session: something the query should find
    ix.upsert_message(&MessageRec { message_id: "old1".into(), session_id: "s0".into(), seq: 1, role: "user".into(), ts: 10, text: "كيف أضبط مهلة الطلب في العميل timeout config".into() }).unwrap();
    ix.upsert_message(&MessageRec { message_id: "old2".into(), session_id: "s0".into(), seq: 2, role: "assistant".into(), ts: 11, text: "اضبط request_timeout في ملف الإعدادات".into() }).unwrap();
    // current session tail: 6 messages, newest last
    for i in 0..6 {
        ix.upsert_message(&MessageRec { message_id: format!("cur{i}"), session_id: "s1".into(), seq: i, role: if i % 2 == 0 { "user" } else { "assistant" }.into(), ts: 100 + i, text: format!("رسالة حالية رقم {i}").into() }).unwrap();
    }
    ix
}

#[test]
fn context_has_tail_then_deduped_hits_within_budget() {
    let ix = build();
    let ctx = ix
        .build_history_context(&HistoryContextRequest { query: "مهلة الطلب".into(), max_bytes: 4096, session_id: Some("s1".into()), recent: 4 })
        .unwrap();
    assert!(ctx.text.starts_with("## Recent\n"), "{}", ctx.text);
    assert!(ctx.text.contains("## Related history\n"));
    // tail: newest 4 of s1, oldest first
    let recent = ctx.text.split("## Related history").next().unwrap();
    assert!(recent.contains("رسالة حالية رقم 2") && recent.contains("رسالة حالية رقم 5"));
    assert!(!recent.contains("رسالة حالية رقم 1"));
    assert!(recent.find("رقم 2").unwrap() < recent.find("رقم 5").unwrap(), "oldest first");
    assert_eq!(ctx.recent_included, 4);
    // hits: the old session messages, none of the tail
    assert!(ctx.hits_included >= 1);
    assert!(!ctx.text[ctx.text.find("## Related history").unwrap()..].contains("رسالة حالية"));
    assert_eq!(ctx.bytes as usize, ctx.text.len());
    assert!(ctx.bytes <= 4096);
}

#[test]
fn budget_prefers_newest_tail_and_trims_hits() {
    let mut ix = build();
    // a very long newest message eats most of the tail budget
    ix.upsert_message(&MessageRec { message_id: "big".into(), session_id: "s1".into(), seq: 9, role: "user".into(), ts: 200, text: "كبيرة ".repeat(200) }).unwrap();
    let ctx = ix
        .build_history_context(&HistoryContextRequest { query: String::new(), max_bytes: 1400, session_id: Some("s1".into()), recent: 7 })
        .unwrap();
    assert!(ctx.text.contains("كبيرة"), "newest tail message kept even over its share");
    assert!(ctx.bytes <= 1400 + 1300, "only the first oversized line may exceed");
    // empty query: no retrieval section
    assert!(!ctx.text.contains("## Related history"));
}

#[test]
fn message_in_tail_is_not_repeated_in_hits() {
    let mut ix = build();
    // query matches a message that is also in the tail
    ix.upsert_message(&MessageRec { message_id: "cur9".into(), session_id: "s1".into(), seq: 9, role: "user".into(), ts: 150, text: "مهلة الطلب مكررة".into() }).unwrap();
    let ctx = ix
        .build_history_context(&HistoryContextRequest { query: "مهلة الطلب مكررة".into(), max_bytes: 8192, session_id: Some("s1".into()), recent: 10 })
        .unwrap();
    assert_eq!(ctx.text.matches("مكررة").count(), 1, "dedupe between tail and hits: {}", ctx.text);
    // included_ids: render order, deduped, covers tail + hits
    assert_eq!(ctx.included_ids.len(), ctx.recent_included + ctx.hits_included);
    assert!(ctx.included_ids.contains(&"cur9".to_string()));
    let dedup: std::collections::HashSet<_> = ctx.included_ids.iter().collect();
    assert_eq!(dedup.len(), ctx.included_ids.len());
}
