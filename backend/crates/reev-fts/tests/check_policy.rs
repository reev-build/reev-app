//! The open_recovering check policy: full integrity check after an unclean
//! shutdown or weekly, plain open otherwise (docs/host-integration.md,
//! docs/on-device-cost.md finding 1).
//!
//! Observability trick: a zeroed late page is caught by `quick_check` but is
//! invisible to a plain open and to queries that only touch early pages, so
//! whether damage is found tells us which path ran.

use reev_fts::durability::RecoveryAction;
use reev_fts::{FtsIndex, MessageRec, Rank, SearchOptions, SessionRec};
use rusqlite::Connection;
use std::path::{Path, PathBuf};

const ROWS: usize = 5000;

fn db_path(d: &Path) -> PathBuf {
    d.join("fts.sqlite")
}
fn marker_path(d: &Path) -> PathBuf {
    d.join("fts.sqlite.open")
}

fn text(i: usize) -> String {
    match i % 4 {
        0 => format!("السَّلامُ عليكم، راجعت الاختبار رقم {i} وكل حاجة سليمة والتشغيل تمام commit id rarex{i}"),
        1 => format!("أحمد كتب الدالة الجديدة ورفعها على المستودع، الإصدار {i} جاهز للنشر deploy now"),
        2 => format!("فشل الاختبار بعد تحديث المكتبة، الخطأ في السطر {i}، لازم نراجع الكود rarey{i}"),
        _ => format!("ملف الإعدادات اتغير في الجلسة دي، القيمة الجديدة {i}، بالكتاب كل الشرح المطلوب"),
    }
}

/// Build the store and close it cleanly (checkpointed, no marker).
fn build(d: &Path) {
    let mut ix = FtsIndex::open(&db_path(d)).unwrap();
    ix.upsert_session(&SessionRec { session_id: "s1".into(), title: "t".into(), project: None, updated_at: 1 }).unwrap();
    let mut ms = vec![MessageRec {
        message_id: "m-early".into(),
        session_id: "s1".into(),
        seq: -1,
        role: "user".into(),
        ts: 0,
        text: "zzearly token planted at the very start".into(),
    }];
    for i in 0..ROWS {
        ms.push(MessageRec {
            message_id: format!("m{i}"),
            session_id: "s1".into(),
            seq: i as i64,
            role: "user".into(),
            ts: i as i64,
            text: text(i),
        });
    }
    ix.upsert_messages(&ms).unwrap();
    ix.wal_checkpoint(reev_fts::durability::CheckpointMode::Truncate).unwrap();
    drop(ix);
}

/// Zero one b-tree page near the end of the main file: `quick_check` catches
/// it, a plain open and early-page queries never see it.
fn zero_late_page(db: &Path) {
    let mut b = std::fs::read(db).unwrap();
    let ps = {
        let v = u16::from_be_bytes([b[16], b[17]]) as usize;
        if v == 1 { 65536 } else { v }
    };
    let pages = b.len() / ps;
    assert!(pages > 10, "db too small for the test: {} pages", pages);
    let at = pages * 9 / 10;
    for x in &mut b[at * ps..(at + 1) * ps] {
        *x = 0;
    }
    std::fs::write(db, b).unwrap();
}

fn early_query_works(ix: &FtsIndex) {
    let hits = ix
        .search("zzearly", &SearchOptions { limit: 5, prefix_last: false, rank: Rank::Relevance, scan_cap: Some(100), ..SearchOptions::default() })
        .unwrap();
    assert_eq!(hits.len(), 1);
}

/// Crash (marker left behind), then restart: the full check must run and must
/// find the zeroed page even though a plain open would not.
#[test]
fn crash_then_restart_runs_full_check() {
    let d = tempfile::tempdir().unwrap();
    build(d.path());
    let (ix, rec) = FtsIndex::open_recovering(&db_path(d.path())).unwrap();
    assert_eq!(rec.action, RecoveryAction::None);
    ix.wal_checkpoint(reev_fts::durability::CheckpointMode::Truncate).unwrap();
    assert!(marker_path(d.path()).exists(), "marker held while open");
    std::mem::forget(ix); // simulate SIGKILL: no Drop, marker stays

    zero_late_page(&db_path(d.path()));
    let (_ix, rec) = FtsIndex::open_recovering(&db_path(d.path())).unwrap();
    assert_ne!(rec.action, RecoveryAction::None, "unclean start must run the full check and find the damage");
    assert!(rec.reason.is_some());
}

/// Clean restart with a fresh check stamp: the full check is skipped, so the
/// zeroed late page is not noticed and early-page queries still work.
#[test]
fn clean_restart_skips_full_check() {
    let d = tempfile::tempdir().unwrap();
    build(d.path());
    {
        let (ix, rec) = FtsIndex::open_recovering(&db_path(d.path())).unwrap();
        assert_eq!(rec.action, RecoveryAction::None);
        drop(ix); // clean close removes the marker and keeps the fresh stamp
    }
    assert!(!marker_path(d.path()).exists(), "clean drop removes the marker");

    zero_late_page(&db_path(d.path()));
    let (ix, rec) = FtsIndex::open_recovering(&db_path(d.path())).unwrap();
    assert_eq!(rec.action, RecoveryAction::None, "clean start skips the full check: damage not noticed yet");
    early_query_works(&ix);
}

/// Damage that hid behind a skipped check is caught when the weekly check
/// comes due.
#[test]
fn weekly_check_catches_skipped_damage() {
    let d = tempfile::tempdir().unwrap();
    build(d.path());
    {
        let (ix, _) = FtsIndex::open_recovering(&db_path(d.path())).unwrap();
        drop(ix);
    }
    zero_late_page(&db_path(d.path()));
    // skipped once (fresh stamp) ...
    {
        let (ix, rec) = FtsIndex::open_recovering(&db_path(d.path())).unwrap();
        assert_eq!(rec.action, RecoveryAction::None);
        early_query_works(&ix);
        drop(ix);
    }
    // ... then the stamp ages past the weekly interval and the next start checks fully
    {
        let c = Connection::open(db_path(d.path())).unwrap();
        c.execute("UPDATE meta SET value='0' WHERE key='last_full_check'", []).unwrap();
    }
    let (_ix, rec) = FtsIndex::open_recovering(&db_path(d.path())).unwrap();
    assert_ne!(rec.action, RecoveryAction::None, "the due weekly check must catch the damage the skip missed");
}

/// No stamp at all (fresh or upgraded install) always takes the full check.
#[test]
fn missing_stamp_means_full_check() {
    let d = tempfile::tempdir().unwrap();
    build(d.path());
    {
        let (ix, _) = FtsIndex::open_recovering(&db_path(d.path())).unwrap();
        drop(ix);
    }
    {
        let c = Connection::open(db_path(d.path())).unwrap();
        c.execute("DELETE FROM meta WHERE key='last_full_check'", []).unwrap();
    }
    zero_late_page(&db_path(d.path()));
    let (_ix, rec) = FtsIndex::open_recovering(&db_path(d.path())).unwrap();
    assert_ne!(rec.action, RecoveryAction::None, "a missing stamp defaults to the safe path");
}
