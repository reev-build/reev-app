use reev_fts::{FtsIndex, MessageRec, Rank, SearchOptions};

fn setup() -> FtsIndex {
    let mut ix = FtsIndex::open_in_memory().unwrap();
    let recs: Vec<MessageRec> = (0..3000)
        .map(|i| MessageRec {
            message_id: format!("m{i}"),
            session_id: format!("s{}", i / 30),
            seq: (i % 30) as i64,
            role: if i % 2 == 0 { "user" } else { "assistant" }.into(),
            ts: i as i64,
            // every message has "في"; every 500th has the rare word; longer text = lower bm25
            text: format!("في {} {}", if i % 500 == 0 { "نادرة" } else { "عادي" }, "حشو ".repeat(i % 7)),
        })
        .collect();
    ix.upsert_messages(&recs).unwrap();
    ix
}
fn ids(h: &[reev_fts::MessageHit]) -> Vec<String> {
    h.iter().map(|x| x.message_id.clone()).collect()
}

#[test]
fn default_is_relevance_and_unchanged() {
    let ix = setup();
    let d = ix.search("في", &SearchOptions::default()).unwrap();
    let e = ix.search("في", &SearchOptions { rank: Rank::Relevance, scan_cap: None, ..Default::default() }).unwrap();
    assert_eq!(ids(&d), ids(&e));
    assert_eq!(d.len(), 20);
    assert!(d.windows(2).all(|w| w[0].score >= w[1].score), "relevance order");
}

#[test]
fn recent_returns_newest_first_with_paging() {
    let ix = setup();
    let o = SearchOptions { rank: Rank::Recent, limit: 5, ..Default::default() };
    let p1 = ix.search("في", &o).unwrap();
    assert_eq!(ids(&p1), vec!["m2999", "m2998", "m2997", "m2996", "m2995"]);
    let p2 = ix.search("في", &SearchOptions { offset: 5, ..o.clone() }).unwrap();
    assert_eq!(ids(&p2)[0], "m2994");
    // filters still apply
    let u = ix.search("في", &SearchOptions { role: Some("user".into()), ..o.clone() }).unwrap();
    assert!(u.iter().all(|h| h.role == "user") && ids(&u)[0] == "m2998");
    // highlights still produced
    assert!(!p1[0].highlights.is_empty());
}

#[test]
fn scan_cap_ranks_only_the_newest_matches() {
    let ix = setup();
    let o = SearchOptions { scan_cap: Some(100), limit: 50, ..Default::default() };
    let h = ix.search("في", &o).unwrap();
    assert_eq!(h.len(), 50);
    assert!(h.iter().all(|x| x.message_id[1..].parse::<i64>().unwrap() >= 2900), "outside the newest 100 matches");
    assert!(h.windows(2).all(|w| w[0].score >= w[1].score));
    // cap above the match count gives exactly the uncapped answer
    let big = ix.search("في", &SearchOptions { scan_cap: Some(10_000), limit: 50, ..Default::default() }).unwrap();
    let full = ix.search("في", &SearchOptions { limit: 50, ..Default::default() }).unwrap();
    assert_eq!(ids(&big), ids(&full));
}

#[test]
fn adaptive_falls_back_only_for_broad_queries() {
    let ix = setup();
    let (h, degraded) = ix.search_adaptive("في", &SearchOptions::default(), 500).unwrap();
    assert!(degraded);
    assert_eq!(ids(&h)[0], "m2999");
    let (h, degraded) = ix.search_adaptive("نادرة", &SearchOptions::default(), 500).unwrap();
    assert!(!degraded);
    assert_eq!(h.len(), 6);
    assert_eq!(ids(&h), ids(&ix.search("نادرة", &SearchOptions::default()).unwrap()));
    assert_eq!(ix.match_count_upto("في", true, 10).unwrap(), 11);
    assert_eq!(ix.match_count_upto("", true, 10).unwrap(), 0);
}
