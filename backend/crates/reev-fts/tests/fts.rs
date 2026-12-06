use reev_fts::*;

fn msg(id: &str, s: &str, seq: i64, role: &str, ts: i64, text: &str) -> MessageRec {
    MessageRec { message_id: id.into(), session_id: s.into(), seq, role: role.into(), ts, text: text.into() }
}
fn sess(id: &str, title: &str, project: Option<&str>, upd: i64) -> SessionRec {
    SessionRec { session_id: id.into(), title: title.into(), project: project.map(Into::into), updated_at: upd }
}
fn sample() -> FtsIndex {
    let mut ix = FtsIndex::open_in_memory().unwrap();
    ix.upsert_session(&sess("s1", "إصلاح مشكلة الدفع", Some("pay"), 100)).unwrap();
    ix.upsert_session(&sess("s2", "Refactor the parser", Some("core"), 200)).unwrap();
    ix.upsert_messages(&[
        msg("m1", "s1", 0, "user", 10, "السَّلامُ عَلَيْكُم، عايز أصلح مشكلة الدفع"),
        msg("m2", "s1", 1, "assistant", 11, "تمام، هنبدأ بمراجعة الإعدادات ثم نختبر"),
        msg("m3", "s2", 0, "user", 20, "Please refactor the parser module and add tests"),
        msg("m4", "s2", 1, "assistant", 21, "The parser now handles résumé and café tokens"),
    ])
    .unwrap();
    ix
}

#[test]
fn normalization_rules() {
    assert_eq!(normalize("مُحَمَّد"), "محمد");
    assert_eq!(normalize("كـــتاب"), "كتاب");
    assert_eq!(normalize("أحمد إبراهيم آمن ٱلله"), "احمد ابراهيم امن الله");
    assert_eq!(normalize("على موسى"), "علي موسي");
    assert_eq!(normalize("کی"), "كي".replace('ي', "ي"));
    assert_eq!(normalize("١٢٣ ۴۵۶"), "123 456");
    assert_eq!(normalize("HeLLo\u{200f}"), "hello");
    // Ta marbuta -> heh is the default since backend/docs/arabic-search-eval.md measured it at no
    // precision cost (macro recall 0.71 -> 0.84, F1 0.81 -> 0.89, precision flat 0.94). The opt-out
    // is what the second line pins, so the default and its escape hatch are both asserted.
    assert_eq!(normalize("مدرسة"), "مدرسه");
    assert_eq!(normalize_without_ta("مدرسة"), "مدرسة");
    assert_eq!(tokens("قال: «مُرحبًا» يا 3ـأصدقاء"), vec!["قال", "مرحبا", "يا", "3اصدقاء"]);
}
fn normalize_without_ta(s: &str) -> String {
    reev_fts::norm::normalize_with(s, &NormOptions { fold_ta_marbuta: false, ..Default::default() })
}

#[test]
fn arabic_search_ignores_diacritics_alef_and_ya_forms() {
    let ix = sample();
    for q in ["السلام", "السَّلامُ", "عليكم", "اصلح", "أصلح", "إصلح", "الدفع"] {
        let h = ix.search(q, &SearchOptions::default()).unwrap();
        assert!(h.iter().any(|x| x.message_id == "m1"), "{q}: {h:?}");
    }
    // ya/alef maqsura: query with ى finds text written with ي and the reverse
    let mut ix = sample();
    ix.upsert_message(&msg("m5", "s1", 2, "user", 12, "مستشفى جديد")).unwrap();
    ix.upsert_message(&msg("m6", "s1", 3, "user", 13, "في مستشفي تاني")).unwrap();
    let h = ix.search("مستشفى", &SearchOptions::default()).unwrap();
    let ids: Vec<_> = h.iter().map(|x| x.message_id.as_str()).collect();
    assert!(ids.contains(&"m5") && ids.contains(&"m6"), "{ids:?}");
    // stored text is untouched
    let (t,): (String,) = {
        let h = ix.search("السلام", &SearchOptions::default()).unwrap();
        (h[0].snippet.clone(),)
    };
    assert!(t.contains("السَّلامُ"), "snippet keeps the original vocalization: {t}");
}

#[test]
fn prefix_and_multi_word_and_phrase() {
    let ix = sample();
    let o = SearchOptions::default();
    assert_eq!(ix.search("بمراج", &o).unwrap()[0].message_id, "m2");
    assert_eq!(ix.search("parser refa", &o).unwrap().len(), 1, "AND semantics, prefix on last word only");
    assert!(ix.search("pars refa", &o).unwrap().is_empty());
    let no_prefix = SearchOptions { prefix_last: false, ..Default::default() };
    assert!(ix.search("pars", &no_prefix).unwrap().is_empty());
    assert_eq!(ix.search("\"parser module\"", &no_prefix).unwrap()[0].message_id, "m3");
    assert!(ix.search("\"module parser\"", &no_prefix).unwrap().is_empty());
    assert_eq!(ix.search("resume cafe", &o).unwrap()[0].message_id, "m4", "latin diacritics folded by the tokenizer");
}

#[test]
fn a_quoted_single_word_is_exact_and_never_a_prefix() {
    let mut ix = FtsIndex::open_in_memory().unwrap();
    ix.upsert_session(&sess("s1", "Payments", None, 10)).unwrap();
    ix.upsert_messages(&[
        msg("p1", "s1", 0, "user", 10, "the payment sheet hangs"),
        msg("p2", "s1", 1, "user", 11, "two payments went through"),
    ])
    .unwrap();
    let o = SearchOptions::default(); // prefix_last is on by default
    let both: Vec<String> = ix.search("payment", &o).unwrap().into_iter().map(|x| x.message_id).collect();
    assert!(both.contains(&"p1".to_string()) && both.contains(&"p2".to_string()),
        "unquoted, the last word is a prefix and reaches payments too: {both:?}");

    let hits = ix.search("\"payment\"", &o).unwrap();
    let exact: Vec<String> = hits.iter().map(|x| x.message_id.clone()).collect();
    assert_eq!(exact, vec!["p1".to_string()], "a quoted word does not match payments");
    assert_eq!(hits[0].explain.terms.len(), 1);
    assert!(!hits[0].explain.terms[0].prefix, "a quoted term is exact, so it is never the prefix term");
    assert_eq!(hits[0].explain.terms[0].count, 1);

    assert!(ix.search("\"paym\"", &o).unwrap().is_empty(), "a quoted prefix matches nothing");
    assert_eq!(ix.search("\"payment sheet\"", &o).unwrap().len(), 1, "longer phrases still work");
}

#[test]
fn hostile_and_empty_queries_are_safe() {
    let ix = sample();
    let o = SearchOptions::default();
    for q in ["", "   ", "...", "\"", "\"\"", "AND OR NOT", "a* NEAR(b c)", "col:x", "'; DROP TABLE messages;--", "(((", "-", "؟،"] {
        let r = ix.search(q, &o);
        assert!(r.is_ok(), "{q:?}: {r:?}");
    }
    assert_eq!(ix.message_count().unwrap(), 4);
    assert!(ix.search_sessions("   ", 5).unwrap().is_empty());
}

#[test]
fn filters_ranking_pagination_and_best_per_session() {
    let mut ix = sample();
    ix.upsert_messages(&[
        msg("m7", "s2", 2, "user", 30, "parser parser parser"),
        msg("m8", "s1", 4, "user", 40, "the parser in the payment service"),
    ])
    .unwrap();
    let all = ix.search("parser", &SearchOptions::default()).unwrap();
    assert_eq!(all.len(), 4);
    assert!(all.windows(2).all(|w| w[0].score >= w[1].score));
    let s2 = SearchOptions { session_id: Some("s2".into()), ..Default::default() };
    assert_eq!(ix.search("parser", &s2).unwrap().len(), 3);
    assert_eq!(ix.search("parser", &SearchOptions { project: Some("pay".into()), ..Default::default() }).unwrap().len(), 1);
    assert_eq!(ix.search("parser", &SearchOptions { role: Some("assistant".into()), ..Default::default() }).unwrap().len(), 1);
    assert_eq!(ix.search("parser", &SearchOptions { since: Some(25), until: Some(35), ..Default::default() }).unwrap().len(), 1);
    let p1 = ix.search("parser", &SearchOptions { limit: 2, ..Default::default() }).unwrap();
    let p2 = ix.search("parser", &SearchOptions { limit: 2, offset: 2, ..Default::default() }).unwrap();
    let ids: std::collections::HashSet<_> = p1.iter().chain(&p2).map(|h| h.message_id.clone()).collect();
    assert_eq!(ids.len(), 4);
    let best = ix.search("parser", &SearchOptions { best_per_session: true, ..Default::default() }).unwrap();
    assert_eq!(best.len(), 2);
    assert_eq!(best.iter().find(|h| h.session_id == "s2").unwrap().message_id, "m7");
}

#[test]
fn snippets_and_highlights_use_utf16_in_the_snippet() {
    let mut ix = FtsIndex::open_in_memory().unwrap();
    let long = format!("{} 😀 الدفع مُهم {}", "كلمة ".repeat(40), "نهاية ".repeat(40));
    ix.upsert_message(&msg("m", "s", 0, "user", 1, &long)).unwrap();
    let h = &ix.search("الدفع", &SearchOptions::default()).unwrap()[0];
    assert!(h.snippet.starts_with('…') && h.snippet.ends_with('…'));
    assert!(h.snippet.chars().count() < 160);
    assert_eq!(h.highlights.len(), 1);
    let u16s: Vec<u16> = h.snippet.encode_utf16().collect();
    let (a, b) = h.highlights[0];
    assert_eq!(String::from_utf16(&u16s[a as usize..b as usize]).unwrap(), "الدفع");
    // vocalized original word highlights as one word
    let mut ix = sample();
    ix.upsert_message(&msg("v", "s1", 9, "user", 9, "قال مُحَمَّد شيئًا")).unwrap();
    let h = &ix.search("محمد", &SearchOptions::default()).unwrap()[0];
    let u: Vec<u16> = h.snippet.encode_utf16().collect();
    let (a, b) = h.highlights[0];
    assert_eq!(String::from_utf16(&u[a as usize..b as usize]).unwrap(), "مُحَمَّد");
}

#[test]
fn session_title_search() {
    let ix = sample();
    // the title is "إصلاح مشكلة الدفع"; ta marbuta is folded by default, so the heh spelling finds it
    let h = ix.search_sessions("مشكله", 5).unwrap();
    assert_eq!(h[0].session_id, "s1", "ta marbuta / heh folded by default");
    let h = ix.search_sessions("اصلاح", 5).unwrap();
    assert_eq!(h[0].session_id, "s1");
    assert_eq!(ix.search_sessions("refac", 5).unwrap()[0].session_id, "s2");
}

#[test]
fn find_in_session_substring_with_original_offsets() {
    let mut ix = FtsIndex::open_in_memory().unwrap();
    ix.upsert_messages(&[
        msg("a", "s", 0, "user", 1, "😀 السَّلامُ عليكم"),
        msg("b", "s", 1, "assistant", 2, "سلام سلام. Salam SALAM"),
        msg("c", "other", 0, "user", 3, "سلام"),
    ])
    .unwrap();
    let m = ix.find_in_session("s", "سلا", 100).unwrap();
    assert_eq!(m.len(), 3, "{m:?}");
    assert_eq!(m.iter().map(|x| x.index).collect::<Vec<_>>(), vec![0, 1, 2]);
    assert_eq!(m[0].message_id, "a");
    // original text range for the vocalized word: emoji (2 units) + space, then "السَّلا"
    let t: Vec<u16> = "😀 السَّلامُ عليكم".encode_utf16().collect();
    assert_eq!(String::from_utf16(&t[m[0].start as usize..m[0].end as usize]).unwrap(), "سَّلا");
    assert_eq!(ix.find_in_session("s", "salam", 100).unwrap().len(), 2);
    assert_eq!(ix.find_in_session("s", "salam", 1).unwrap().len(), 1, "max caps the list");
    assert!(ix.find_in_session("s", "  ", 10).unwrap().is_empty());
    assert!(ix.find_in_session("nope", "سلام", 10).unwrap().is_empty());
}

#[test]
fn a_fully_quoted_find_query_searches_for_the_text_inside() {
    let mut ix = FtsIndex::open_in_memory().unwrap();
    ix.upsert_messages(&[
        msg("a", "s", 0, "user", 1, "the payment sheet hangs"),
        msg("b", "s", 1, "assistant", 2, "he said \"payment\" twice: payment"),
    ])
    .unwrap();
    let plain = ix.find_in_session("s", "payment", 100).unwrap();
    assert_eq!(plain.len(), 3, "{plain:?}");
    let quoted = ix.find_in_session("s", "\"payment\"", 100).unwrap();
    assert_eq!(quoted.len(), 3, "quoting a word searches for the word, not for the quote characters");
    assert_eq!(quoted.iter().map(|m| m.message_id.as_str()).collect::<Vec<_>>(), vec!["a", "b", "b"]);
    assert_eq!(ix.find_in_session("s", "  \"payment\"  ", 100).unwrap().len(), 3, "surrounding space is fine");
    // Anything that is not one fully quoted run stays literal, rather than being half-stripped.
    // The fixture's second message is `he said "payment" twice: payment`, so the literal `payment"`
    // and `"payment` each occur exactly once. One hit is the proof that the query stayed literal:
    // three would mean it was half-stripped to `payment`, which is the failure these lines catch.
    let trailing_quote = ix.find_in_session("s", "payment\"", 100).unwrap();
    assert_eq!(trailing_quote.len(), 1, "a half-quoted query stays literal: {trailing_quote:?}");
    assert_eq!(trailing_quote[0].message_id, "b");
    let leading_quote = ix.find_in_session("s", "\"payment", 100).unwrap();
    assert_eq!(leading_quote.len(), 1, "a half-quoted query stays literal: {leading_quote:?}");
    assert_eq!(leading_quote[0].message_id, "b");
    assert!(ix.find_in_session("s", "\"payment\" \"sheet\"", 100).unwrap().is_empty(), "two quoted runs stay literal");
    assert!(ix.find_in_session("s", "\"\"", 100).unwrap().is_empty(), "an empty quoted query matches nothing");
}

#[test]
fn upsert_replaces_and_delete_cleans_the_index() {
    let mut ix = sample();
    ix.upsert_message(&msg("m3", "s2", 0, "user", 20, "completely different words")).unwrap();
    assert!(ix.search("refactor", &SearchOptions { session_id: Some("s2".into()), ..Default::default() }).unwrap().iter().all(|h| h.message_id != "m3"));
    assert_eq!(ix.search("different", &SearchOptions::default()).unwrap().len(), 1);
    assert_eq!(ix.message_count().unwrap(), 4);
    assert!(ix.delete_message("m3").unwrap());
    assert!(!ix.delete_message("m3").unwrap());
    assert!(ix.search("different", &SearchOptions::default()).unwrap().is_empty());
    assert!(ix.delete_session("s1").unwrap());
    assert!(ix.search("الدفع", &SearchOptions::default()).unwrap().is_empty());
    assert!(ix.search_sessions("اصلاح", 5).unwrap().is_empty());
    assert_eq!((ix.session_count().unwrap(), ix.message_count().unwrap()), (1, 1));
    ix.integrity_check().unwrap();
    ix.optimize().unwrap();
}

#[test]
fn moving_a_message_between_sessions_and_session_rename() {
    let mut ix = sample();
    ix.upsert_message(&msg("m3", "s1", 7, "user", 20, "Please refactor the parser module and add tests")).unwrap();
    let h = ix.search("refactor", &SearchOptions { session_id: Some("s1".into()), ..Default::default() }).unwrap();
    assert_eq!(h.len(), 1);
    ix.upsert_session(&sess("s2", "Renamed thing", Some("core"), 300)).unwrap();
    assert!(ix.search_sessions("parser", 5).unwrap().is_empty());
    assert_eq!(ix.search_sessions("renamed", 5).unwrap().len(), 1);
    assert_eq!(ix.get_session("s2").unwrap().unwrap().updated_at, 300);
}

#[test]
fn reopens_from_disk_and_rebuilds_when_normalizer_version_changes() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("fts.sqlite");
    {
        let mut ix = FtsIndex::open(&p).unwrap();
        ix.upsert_session(&sess("s", "t", None, 1)).unwrap();
        ix.upsert_message(&msg("m", "s", 0, "user", 1, "أهلاً بالعالم")).unwrap();
        assert!(!ix.rebuilt_on_open());
    }
    {
        let ix = FtsIndex::open(&p).unwrap();
        assert!(!ix.rebuilt_on_open());
        assert_eq!(ix.search("اهلا", &SearchOptions::default()).unwrap().len(), 1);
    }
    // simulate an index built by an older normalizer: wrong index text and old version stamp
    {
        let c = rusqlite::Connection::open(&p).unwrap();
        c.execute("UPDATE msg_fts SET body='stale'", []).unwrap();
        c.execute("UPDATE meta SET value='0' WHERE key='norm_version'", []).unwrap();
    }
    let ix = FtsIndex::open(&p).unwrap();
    assert!(ix.rebuilt_on_open());
    assert_eq!(ix.search("اهلا", &SearchOptions::default()).unwrap().len(), 1);
    assert!(ix.search("stale", &SearchOptions::default()).unwrap().is_empty());
    ix.integrity_check().unwrap();
}

#[test]
fn bulk_load_is_fast_enough() {
    let mut ix = FtsIndex::open_in_memory().unwrap();
    let batch: Vec<MessageRec> = (0..20_000)
        .map(|i| msg(&format!("m{i}"), &format!("s{}", i % 200), i, "user", i, &format!("رسالة رقم {i} عن المشروع number{} فريق", i % 97)))
        .collect();
    let t = std::time::Instant::now();
    ix.upsert_messages(&batch).unwrap();
    let load = t.elapsed();
    let t = std::time::Instant::now();
    let h = ix.search("المشروع number5", &SearchOptions::default()).unwrap();
    let q = t.elapsed();
    assert_eq!(h.len(), 20);
    assert!(load.as_secs() < 20 && q.as_millis() < 500, "load {load:?} query {q:?}");
    eprintln!("20k msgs load {load:?}, query {q:?}");
}

#[test]
fn retrieve_packs_hits_under_the_byte_budget() {
    let mut ix = FtsIndex::open_in_memory().unwrap();
    ix.upsert_session(&SessionRec { session_id: "s".into(), title: "t".into(), project: None, updated_at: 1 }).unwrap();
    for i in 0..10 {
        ix.upsert_message(&MessageRec {
            message_id: format!("m{i}"),
            session_id: "s".into(),
            seq: i,
            role: "user".into(),
            ts: i,
            text: format!("commonterm {}", "padding ".repeat(30)),
        })
        .unwrap();
    }
    let o = SearchOptions { limit: 10, prefix_last: false, ..SearchOptions::default() };
    let all = ix.retrieve("commonterm", &o, u64::MAX).unwrap();
    assert_eq!(all.hits.len(), 10);
    assert!(all.bytes > 0);

    // tight budget: fewer hits, never zero, monotonic in the budget
    let tight = ix.retrieve("commonterm", &o, 200).unwrap();
    assert!(tight.hits.len() < 10 && !tight.hits.is_empty());
    assert_eq!(tight.scanned, 10);
    assert!(tight.bytes <= 200 + all.bytes / 10, "first hit may exceed the budget, the rest may not");
    let mid = ix.retrieve("commonterm", &o, 500).unwrap();
    assert!(mid.hits.len() >= tight.hits.len());
    // hits stay in rank order
    let scores: Vec<f64> = mid.hits.iter().map(|h| h.score).collect();
    assert!(scores.windows(2).all(|w| w[0] >= w[1]));
}
