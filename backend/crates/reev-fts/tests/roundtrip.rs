//! Property-style round trips for the FTS index: export/import and whole-database backup with seeded random
//! Arabic-heavy text, including messages of about a megabyte. Failures replay from the seed.
#[path = "../../reev-data/tests/common/torn.rs"]
mod torn;
use reev_fts::{ExportOptions, FtsIndex, ImportMode, MessageRec, SearchOptions, SessionRec};
use torn::*;

fn corpus(seed: u64, n: usize, big: bool) -> (Vec<SessionRec>, Vec<MessageRec>) {
    let mut r = Rng(seed * 104729);
    let sessions: Vec<SessionRec> = (0..6)
        .map(|i| SessionRec { session_id: format!("s{i}"), title: random_text(&mut r, 1, 40), project: if i % 2 == 0 { Some(format!("p{i}")) } else { None }, updated_at: i as i64 * 1000 })
        .collect();
    let msgs = (0..n)
        .map(|i| {
            let len = if big && i == 0 { 900_000 } else { 1 + r.below(400) as usize };
            MessageRec { message_id: format!("m{i}"), session_id: format!("s{}", r.below(6)), seq: i as i64, role: if i % 2 == 0 { "user".into() } else { "assistant".into() }, ts: 1_000 + i as i64, text: random_text(&mut r, len.min(1), len) }
        })
        .collect();
    (sessions, msgs)
}

fn load(ix: &mut FtsIndex, s: &[SessionRec], m: &[MessageRec]) {
    for x in s {
        ix.upsert_session(x).unwrap();
    }
    ix.upsert_messages(m).unwrap();
}

fn dump(path: &std::path::Path) -> (Vec<(String, String, Option<String>, i64)>, Vec<(String, String, i64, String, i64, String)>) {
    let c = rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let s = c
        .prepare("SELECT session_id,title,project,updated_at FROM sessions ORDER BY session_id")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .map(|x| x.unwrap())
        .collect();
    let m = c
        .prepare("SELECT message_id,session_id,seq,role,ts,text FROM messages ORDER BY message_id")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))
        .unwrap()
        .map(|x| x.unwrap())
        .collect();
    (s, m)
}

fn same_search(a: &FtsIndex, b: &FtsIndex, queries: &[String], ctx: &str) {
    for q in queries {
        let o = SearchOptions { limit: 100, ..Default::default() };
        let ha: Vec<_> = a.search(q, &o).unwrap().into_iter().map(|h| (h.message_id, h.snippet)).collect();
        let hb: Vec<_> = b.search(q, &o).unwrap().into_iter().map(|h| (h.message_id, h.snippet)).collect();
        assert_eq!(ha, hb, "{ctx}: query {q:?}");
    }
}

fn probe_queries(m: &[MessageRec]) -> Vec<String> {
    let mut v = vec![];
    for x in m.iter().take(25) {
        if let Some(w) = reev_fts::tokens(&x.text).into_iter().find(|w| w.chars().count() >= 3) {
            v.push(w);
        }
    }
    v.push("السلام".into());
    v
}

#[test]
fn export_import_round_trip_is_exact() {
    for seed in 1..=12u64 {
        let d = tempfile::tempdir().unwrap();
        let (s, m) = corpus(seed, 40 + (seed as usize * 13) % 150, false);
        let mut a = FtsIndex::open(&d.path().join("a.sqlite")).unwrap();
        load(&mut a, &s, &m);
        let rep = a.export_to(&d.path().join("x.jsonl"), &ExportOptions { created_at: 5, ..Default::default() }).unwrap();
        assert_eq!(rep.messages as usize, m.len(), "seed {seed}");
        let mut b = FtsIndex::open(&d.path().join("b.sqlite")).unwrap();
        let ir = b.import_from(&d.path().join("x.jsonl"), ImportMode::Merge).unwrap();
        assert_eq!(ir.messages_upserted as usize, m.len());
        b.integrity_check().unwrap();
        assert_eq!(dump(&d.path().join("a.sqlite")), dump(&d.path().join("b.sqlite")), "seed {seed}");
        same_search(&a, &b, &probe_queries(&m), &format!("seed {seed}"));
    }
}

#[test]
fn megabyte_message_round_trips_and_stays_searchable() {
    let d = tempfile::tempdir().unwrap();
    let (s, mut m) = corpus(77, 10, true);
    m[0].text.push_str(" كلمةفريدةجدا ");
    let mut a = FtsIndex::open(&d.path().join("a.sqlite")).unwrap();
    load(&mut a, &s, &m);
    a.export_to(&d.path().join("x.jsonl"), &ExportOptions::default()).unwrap();
    let mut b = FtsIndex::open(&d.path().join("b.sqlite")).unwrap();
    b.import_from(&d.path().join("x.jsonl"), ImportMode::Merge).unwrap();
    assert_eq!(dump(&d.path().join("a.sqlite")).1[0].5.len(), dump(&d.path().join("b.sqlite")).1[0].5.len());
    let hits = b.search("كلمةفريدةجدا", &SearchOptions::default()).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].message_id, "m0");
}

#[test]
fn whole_database_backup_opens_identical() {
    for seed in 1..=8u64 {
        let d = tempfile::tempdir().unwrap();
        let (s, m) = corpus(seed + 100, 80, false);
        let mut a = FtsIndex::open(&d.path().join("a.sqlite")).unwrap();
        load(&mut a, &s, &m);
        let dest = d.path().join("bk/copy.sqlite");
        a.backup_database(&dest).unwrap();
        let b = FtsIndex::open(&dest).unwrap();
        b.deep_check().unwrap();
        assert_eq!(dump(&d.path().join("a.sqlite")), dump(&dest), "seed {seed}");
        same_search(&a, &b, &probe_queries(&m), &format!("seed {seed}"));
    }
}

#[test]
fn rebuild_after_backup_gives_the_same_search_results() {
    // the index is derived data: rebuilding it from the stored text must not change what a query finds
    let d = tempfile::tempdir().unwrap();
    let (s, m) = corpus(5, 120, false);
    let mut a = FtsIndex::open(&d.path().join("a.sqlite")).unwrap();
    load(&mut a, &s, &m);
    let b = FtsIndex::open(&{
        let p = d.path().join("b.sqlite");
        a.backup_database(&p).unwrap();
        p
    })
    .unwrap();
    let mut b = b;
    b.rebuild().unwrap();
    same_search(&a, &b, &probe_queries(&m), "rebuild");
}
