//! Ranking evidence: every hit carries the per-term occurrences that explain its position, counted in
//! the same pass that builds the snippet.
use reev_fts::hub::{hit_json, Hub, HubConfig};
use reev_fts::{FtsIndex, MessageRec, SearchOptions, SessionRec};
use serde_json::json;

fn msg(id: &str, session: &str, seq: i64, text: &str) -> MessageRec {
    MessageRec { message_id: id.into(), session_id: session.into(), seq, role: "user".into(), ts: seq * 10, text: text.into() }
}

fn seeded() -> FtsIndex {
    let mut ix = FtsIndex::open_in_memory().unwrap();
    ix.upsert_session(&SessionRec { session_id: "s1".into(), title: "Payment retry plan".into(), project: None, updated_at: 10 }).unwrap();
    ix.upsert_session(&SessionRec { session_id: "s2".into(), title: "Parser notes".into(), project: None, updated_at: 20 }).unwrap();
    ix.upsert_message(&msg("m1", "s1", 0, "the payment sheet hangs on retry, payment again")).unwrap();
    ix.upsert_message(&msg("m2", "s2", 0, "the payment row is fine")).unwrap();
    ix
}

#[test]
fn a_hit_explains_each_term_with_its_own_count() {
    let ix = seeded();
    let hits = ix.search("payment", &SearchOptions::default()).unwrap();
    let h = hits.iter().find(|h| h.message_id == "m1").unwrap();
    assert_eq!(h.explain.terms.len(), 1);
    assert_eq!(h.explain.terms[0].term, "payment");
    assert_eq!(h.explain.terms[0].count, 2, "counted over the whole message, not the snippet window");
    // prefix_last is on by default and this is the only, so last, term: it is applied as a prefix, because
    // the index cannot know "payment" is a whole word. The not-a-prefix case is the first of two terms.
    assert!(h.explain.terms[0].prefix);
    assert_eq!(h.explain.terms[0].in_title, 1);
    assert!(h.explain.in_title, "the session title matches too");
    // a session whose title does not match says so
    let h2 = hits.iter().find(|h| h.message_id == "m2").unwrap();
    assert!(!h2.explain.in_title);
    assert_eq!(h2.explain.terms[0].in_title, 0);
    assert_eq!(h2.explain.terms[0].count, 1);
}

#[test]
fn every_query_term_gets_its_own_row_in_query_order() {
    let ix = seeded();
    let hits = ix.search("payment hangs", &SearchOptions::default()).unwrap();
    let h = hits.iter().find(|h| h.message_id == "m1").unwrap();
    let terms: Vec<(&str, u32)> = h.explain.terms.iter().map(|t| (t.term.as_str(), t.count)).collect();
    assert_eq!(terms, vec![("payment", 2), ("hangs", 1)]);
    assert!(!h.explain.terms[0].prefix, "a term that is not last is matched whole");
    assert!(h.explain.terms[1].prefix, "the last term is the prefix term");
}

#[test]
fn the_last_term_is_reported_as_a_prefix_when_it_is_one() {
    let ix = seeded();
    let hits = ix.search("paym", &SearchOptions::default()).unwrap();
    let h = hits.iter().find(|h| h.message_id == "m1").unwrap();
    assert!(h.explain.terms[0].prefix, "search-as-you-type matches the last term as a prefix");
    assert_eq!(h.explain.terms[0].count, 2);
    // the same word without the prefix flag is not a prefix match
    let plain = SearchOptions { prefix_last: false, ..Default::default() };
    assert!(ix.search("paym", &plain).unwrap().is_empty());
}

#[test]
fn a_quoted_phrase_is_one_term() {
    let ix = seeded();
    let hits = ix.search("\"payment sheet\"", &SearchOptions::default()).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].explain.terms.len(), 1);
    assert_eq!(hits[0].explain.terms[0].term, "payment sheet");
    assert_eq!(hits[0].explain.terms[0].count, 1, "a phrase counts as one occurrence");
    // "Payment retry plan" carries "payment" but not the phrase: summing the phrase's words would claim a
    // title match that is not there.
    assert_eq!(hits[0].explain.terms[0].in_title, 0);
    assert!(!hits[0].explain.in_title);
}

#[test]
fn a_phrase_counts_each_run_and_matches_the_title_as_a_phrase() {
    let mut ix = FtsIndex::open_in_memory().unwrap();
    ix.upsert_session(&SessionRec { session_id: "s3".into(), title: "Payment sheet redesign".into(), project: None, updated_at: 5 }).unwrap();
    ix.upsert_message(&msg("m3", "s3", 0, "the payment sheet, then the payment sheet again")).unwrap();
    let hits = ix.search("\"payment sheet\"", &SearchOptions::default()).unwrap();
    let h = &hits[0];
    assert_eq!(h.explain.terms.len(), 1);
    assert_eq!(h.explain.terms[0].count, 2, "two runs of the phrase, not the sum of its words");
    assert_eq!(h.explain.terms[0].in_title, 1, "the title carries the phrase");
    assert!(h.explain.in_title);
}

#[test]
fn the_wire_shape_carries_the_evidence_and_the_ranking_mode() {
    let d = tempfile::tempdir().unwrap();
    let mut ix = FtsIndex::open(&d.path().join("fts.db")).unwrap();
    for (id, session, seq, text) in [
        ("m1", "s1", 0, "the payment sheet hangs on retry, payment again"),
        ("m2", "s2", 0, "the payment row is fine"),
    ] {
        ix.upsert_message(&msg(id, session, seq, text)).unwrap();
    }
    ix.upsert_session(&SessionRec { session_id: "s1".into(), title: "Payment retry plan".into(), project: None, updated_at: 10 }).unwrap();
    drop(ix);
    let mut hub = Hub::open(HubConfig {
        fts_db: d.path().join("fts.db"),
        cli_db: None,
        export_dir: d.path().join("exp"),
        backup_dir: d.path().join("bak"),
        engine_sessions: None,
        feed: Default::default(),
    })
    .unwrap();
    let r = hub.call("search.messages", &json!({"query": "payment"})).unwrap();
    assert_eq!(r["ranking"]["mode"], json!("relevance"));
    assert_eq!(r["ranking"]["scanCap"], json!(null));
    let first = &r["hits"][0];
    assert_eq!(first["explain"]["inTitle"], json!(true));
    assert_eq!(first["explain"]["terms"][0]["term"], json!("payment"));
    assert_eq!(first["explain"]["terms"][0]["count"], json!(2));
    assert_eq!(first["explain"]["terms"][0]["inTitle"], json!(1));
    // the recent mode is named, so a caller never presents a recency order as a relevance score
    let recent = hub.call("search.messages", &json!({"query": "payment", "rank": "recent"})).unwrap();
    assert_eq!(recent["ranking"]["mode"], json!("recent"));
    assert_eq!(recent["hits"][0]["messageId"], json!("m2"), "newest index entry first");
    // one serializer for both paths: the channel's hit is exactly the shared helper's output
    let ix = FtsIndex::open(&d.path().join("fts.db")).unwrap();
    let h = ix.search("payment", &SearchOptions::default()).unwrap();
    assert_eq!(hit_json(&h[0]), first.clone());
}
