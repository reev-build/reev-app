//! FTS index compaction: freed pages reclaimed after deletes, search intact, small indexes untouched.
use reev_data::compact::CompactPolicy;
use reev_fts::{FtsIndex, MessageRec, SearchOptions};

fn rec(i: usize) -> MessageRec {
    MessageRec { message_id: format!("m{i}"), session_id: format!("s{}", i % 20), seq: i as i64, role: "user".into(), ts: i as i64, text: format!("رسالة رقم {i} فيها كلام كتير عن الاختبار والتشغيل hello {i}") }
}

fn len(p: &std::path::Path) -> u64 {
    std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

#[test]
fn compact_after_mass_delete_shrinks_the_index_and_keeps_search() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("f.sqlite");
    let mut ix = FtsIndex::open(&p).unwrap();
    for chunk in 0..50 {
        ix.upsert_messages(&(chunk * 400..(chunk + 1) * 400).map(rec).collect::<Vec<_>>()).unwrap(); // 20k messages
    }
    ix.maintenance().unwrap();
    let before = len(&p);
    for i in 0..20000 {
        if i % 4 != 0 {
            ix.delete_message(&format!("m{i}")).unwrap(); // delete 75%
        }
    }
    let rep = ix.compact(Some(&p), &CompactPolicy::default()).unwrap();
    assert!(rep.vacuumed, "75% deleted must vacuum: {rep:?}");
    assert!(rep.bytes_after < before / 2, "{before} -> {}", rep.bytes_after);
    assert_eq!(ix.message_count().unwrap(), 5000);
    let hits = ix.search("1996", &SearchOptions { limit: 10, prefix_last: false, ..Default::default() }).unwrap();
    assert!(hits.iter().any(|h| h.message_id == "m1996"), "surviving message still searchable");
    ix.deep_check().unwrap();
}

#[test]
fn compact_leaves_a_small_healthy_index_alone() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("f.sqlite");
    let mut ix = FtsIndex::open(&p).unwrap();
    ix.upsert_messages(&(0..50).map(rec).collect::<Vec<_>>()).unwrap();
    let rep = ix.compact(Some(&p), &CompactPolicy::default()).unwrap();
    assert!(!rep.vacuumed, "small healthy index: {rep:?}");
    assert_eq!(ix.message_count().unwrap(), 50);
}
