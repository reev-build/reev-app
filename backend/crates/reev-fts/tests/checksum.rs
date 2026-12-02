//! v3 message checksums: in-place upgrade stamps existing rows, writes keep sums current, and a
//! damaged text or sum fails `deep_check` so `open_recovering` repairs instead of serving altered text.
use reev_fts::durability::RecoveryAction;
use reev_fts::{FtsError, FtsIndex, MessageRec};
use rusqlite::Connection;

fn rec(i: usize) -> MessageRec {
    MessageRec { message_id: format!("m{i}"), session_id: format!("s{}", i % 5), seq: i as i64, role: "user".into(), ts: i as i64, text: format!("رسالة رقم {i} السَّلامُ عليكم hello {i}") }
}

/// Open, fill, then strip every v3 artifact: the file is exactly what build v2 left on disk.
fn make_v2(path: &std::path::Path, n: usize) {
    {
        let mut ix = FtsIndex::open(path).unwrap();
        ix.upsert_messages(&(0..n).map(rec).collect::<Vec<_>>()).unwrap();
    }
    let c = Connection::open(path).unwrap();
    c.execute_batch("ALTER TABLE messages DROP COLUMN sum; DELETE FROM _reev_migrations WHERE version=3;").unwrap();
    let _: i64 = c.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0)).unwrap();
}

#[test]
fn v2_database_upgrades_in_place_and_every_row_gets_its_sum() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("f.sqlite");
    make_v2(&p, 300);
    let ix = FtsIndex::open(&p).unwrap();
    assert!(d.path().join("fts-backups/pre-v2-to-v3.sqlite").exists(), "pre-migration backup");
    ix.deep_check().unwrap();
    ix.checksum_check().unwrap();
    assert_eq!(ix.message_count().unwrap(), 300);
    // text survived the upgrade byte for byte (spot-check across the range, including Arabic)
    let c = Connection::open(&p).unwrap();
    for i in [0usize, 7, 42, 150, 299] {
        let t: String = c.query_row("SELECT text FROM messages WHERE message_id=?1", [format!("m{i}")], |r| r.get(0)).unwrap();
        assert_eq!(t, rec(i).text, "m{i}");
    }
}

#[test]
fn writes_keep_the_sum_current() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("f.sqlite");
    let mut ix = FtsIndex::open(&p).unwrap();
    ix.upsert_message(&rec(1)).unwrap();
    ix.upsert_message(&MessageRec { text: "نص مختلف تماماً".into(), ..rec(1) }).unwrap(); // same id, new text
    ix.checksum_check().unwrap();
    ix.delete_message("m1").unwrap();
    ix.upsert_messages(&(0..50).map(rec).collect::<Vec<_>>()).unwrap();
    ix.deep_check().unwrap();
}

#[test]
fn flipped_text_fails_deep_check_and_open_recovering_repairs() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("f.sqlite");
    {
        let mut ix = FtsIndex::open(&p).unwrap();
        ix.upsert_messages(&(0..100).map(rec).collect::<Vec<_>>()).unwrap();
        ix.maintenance().unwrap();
    }
    // damage the stored text the way a bit flip would, leaving the sum stale
    Connection::open(&p).unwrap().execute("UPDATE messages SET text = text || 'x' WHERE message_id = 'm42'", []).unwrap();
    let ix = FtsIndex::open(&p).unwrap();
    assert!(matches!(ix.deep_check(), Err(FtsError::Integrity(_))), "deep_check must catch the stale sum");
    assert!(matches!(ix.checksum_check(), Err(FtsError::Integrity(_))));
    drop(ix);
    let (ix, rec_) = FtsIndex::open_recovering(&p).unwrap();
    assert!(rec_.needs_resync(), "damaged store must be replaced, not served");
    assert!(matches!(rec_.action, RecoveryAction::Recreated | RecoveryAction::RestoredBackup(_)));
    ix.deep_check().unwrap();
}

#[test]
fn flipped_sum_and_null_sum_are_caught() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("f.sqlite");
    let mut ix = FtsIndex::open(&p).unwrap();
    ix.upsert_messages(&(0..10).map(rec).collect::<Vec<_>>()).unwrap();
    let c = Connection::open(&p).unwrap();
    c.execute("UPDATE messages SET sum = 'deadbeef' WHERE message_id = 'm3'", []).unwrap();
    assert!(ix.checksum_check().is_err(), "wrong sum");
    c.execute("UPDATE messages SET sum = NULL WHERE message_id = 'm3'", []).unwrap();
    assert!(ix.checksum_check().is_err(), "missing sum");
    c.execute("UPDATE messages SET sum = (SELECT sum FROM messages WHERE message_id='m4') WHERE message_id = 'm3'", []).unwrap();
    assert!(ix.checksum_check().is_err(), "another row's sum is still a mismatch");
    drop(c);
    // repairing the row (a resync would upsert the true text) makes it healthy again
    ix.upsert_message(&rec(3)).unwrap();
    ix.deep_check().unwrap();
}
