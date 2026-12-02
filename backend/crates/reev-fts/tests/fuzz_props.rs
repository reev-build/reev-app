//! Property/fuzz pass over the FTS index: random Arabic/Latin/emoji/RTL-mark
//! text, random queries (including FTS5 metacharacters), and export/import
//! under random truncation. Hand-rolled deterministic RNG (no new deps).
use reev_fts::*;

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
    fn below(&mut self, n: usize) -> usize {
        (self.next() as usize) % n
    }
}

/// Building blocks: Arabic (with diacritics/tatweel), Latin, digits, emoji
/// (incl. ZWJ sequences), bidi control marks, whitespace, FTS5 syntax chars.
const PIECES: &[&str] = &[
    "كلمة", "البحث", "مَكْتَب", "مســـاحة", "٣رقم", "token", "Hello", "x42", "🙂", "👨‍👩‍👧‍👦", "🏳️‍🌈",
    "\u{200F}", "\u{200E}", "\u{0640}", "ً", " ", "  ", "\n", "\t", "\"", "*", "(", ")", ":", "^", "NEAR", "OR", "AND", "أ", "é", "ß",
];

fn random_text(r: &mut Rng) -> String {
    let n = r.below(40);
    let mut s = String::new();
    for _ in 0..n {
        s.push_str(PIECES[r.below(PIECES.len())]);
        if r.below(4) == 0 {
            s.push(' ');
        }
    }
    s
}

fn build_random(seed: u64, msgs: usize) -> (tempfile::TempDir, FtsIndex, Vec<(String, String)>) {
    let d = tempfile::tempdir().unwrap();
    let mut ix = FtsIndex::open(&d.path().join("fts.sqlite")).unwrap();
    let mut r = Rng(seed);
    let mut planted: Vec<(String, String)> = vec![];
    for s in 0..5 {
        ix.upsert_session(&SessionRec { session_id: format!("s{s}"), title: random_text(&mut r), project: None, updated_at: s }).unwrap();
    }
    let mut ms = vec![];
    for i in 0..msgs {
        let mut text = random_text(&mut r);
        if i % 30 == 0 {
            let tok = format!("نادر{i}ز");
            text = format!("{text} {tok}");
            planted.push((format!("m{i}"), tok));
        }
        ms.push(MessageRec {
            message_id: format!("m{i}"),
            session_id: format!("s{}", i % 5),
            seq: i as i64,
            role: ["user", "assistant", "system"][i % 3].into(),
            ts: i as i64,
            text,
        });
    }
    ix.upsert_messages(&ms).unwrap();
    (d, ix, planted)
}

#[test]
fn ingest_search_roundtrip_random_unicode() {
    let (_d, ix, planted) = build_random(0xF00D1234, 1500);
    assert_eq!(ix.message_count().unwrap(), 1500);
    ix.integrity_check().unwrap();
    // every planted rare token finds its message
    for (mid, tok) in &planted {
        let hits = ix.search(tok, &SearchOptions { limit: 10, ..SearchOptions::default() }).unwrap();
        assert!(hits.iter().any(|h| &h.message_id == mid), "planted token {tok} did not find {mid}");
    }
    // random queries, including FTS5 metacharacters and bidi marks: never panic, never error
    let mut r = Rng(0xABCDEF);
    for _ in 0..500 {
        let q = random_text(&mut r);
        ix.search(&q, &SearchOptions::default()).unwrap_or_else(|e| panic!("query {q:?} errored: {e}"));
        ix.retrieve(&q, &SearchOptions::default(), 4096).unwrap_or_else(|e| panic!("retrieve {q:?} errored: {e}"));
    }
    // huge single message + empty message
    let mut ix2 = ix;
    ix2.upsert_message(&MessageRec { message_id: "huge".into(), session_id: "s0".into(), seq: 9999, role: "user".into(), ts: 9999, text: random_text(&mut Rng(9)).repeat(500) }).unwrap();
    ix2.upsert_message(&MessageRec { message_id: "empty".into(), session_id: "s0".into(), seq: 10000, role: "user".into(), ts: 10000, text: String::new() }).unwrap();
    ix2.integrity_check().unwrap();
}

#[test]
fn export_import_roundtrip_random_truncation() {
    let (d, ix, _) = build_random(0xBEEF42, 1200);
    for compress in [None, Some(3)] {
        let f = d.path().join(if compress.is_some() { "z.reevx" } else { "p.reevx" });
        let rep = ix.export_to(&f, &ExportOptions { session_ids: None, created_at: 1, compress, ..Default::default() }).unwrap();
        let bytes = std::fs::read(&f).unwrap();
        assert_eq!(bytes.len() as u64, rep.bytes);
        // full round-trip: same counts, same search results
        let mut b = FtsIndex::open(&d.path().join("full.sqlite")).unwrap();
        b.import_from(&f, ImportMode::Merge).unwrap();
        assert_eq!(b.message_count().unwrap(), 1200);
        for q in ["نادر30ز", "كلمة", "🙂"] {
            let a: Vec<_> = ix.search(q, &SearchOptions { limit: 50, ..Default::default() }).unwrap().into_iter().map(|h| h.message_id).collect();
            let c: Vec<_> = b.search(q, &SearchOptions { limit: 50, ..Default::default() }).unwrap().into_iter().map(|h| h.message_id).collect();
            assert_eq!(a, c, "search {q:?} differs after round-trip");
        }
        // random truncations: must error, never panic, target stays usable
        let mut r = Rng(0x77);
        for i in 0..30 {
            let cut = if i == 0 { 0 } else { r.below(bytes.len()) };
            let tf = d.path().join(format!("t{cut}.reevx"));
            std::fs::write(&tf, &bytes[..cut]).unwrap();
            let mut t = FtsIndex::open(&d.path().join(format!("t{cut}.sqlite"))).unwrap();
            let res = t.import_from(&tf, ImportMode::Merge);
            assert!(res.is_err(), "truncated to {cut}/{} bytes imported OK", bytes.len());
            t.upsert_message(&MessageRec { message_id: "after".into(), session_id: "s0".into(), seq: 1, role: "user".into(), ts: 1, text: "بعد الاستيراد الفاشل".into() }).unwrap();
        }
    }
}
