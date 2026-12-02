use reev_fts::*;
use std::fs;

fn fill(ix: &mut FtsIndex) {
    ix.upsert_session(&SessionRec { session_id: "s1".into(), title: "جلسة أولى".into(), project: Some("p".into()), updated_at: 5 }).unwrap();
    ix.upsert_session(&SessionRec { session_id: "s2".into(), title: "Second 😀".into(), project: None, updated_at: 9 }).unwrap();
    for (i, (s, t)) in [("s1", "مرحبا بالعالم\nسطر ثاني \"اقتباس\""), ("s1", "الرد"), ("s2", "line with \\ backslash and 😀")].iter().enumerate() {
        ix.upsert_message(&MessageRec { message_id: format!("m{i}"), session_id: s.to_string(), seq: i as i64, role: "user".into(), ts: i as i64, text: t.to_string() }).unwrap();
    }
}

#[test]
fn export_import_roundtrip_is_lossless_and_reindexed() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("out/all.reevx");
    let mut a = FtsIndex::open_in_memory().unwrap();
    fill(&mut a);
    let r = a.export_to(&f, &ExportOptions { session_ids: None, created_at: 1, ..Default::default() }).unwrap();
    assert_eq!((r.sessions, r.messages), (2, 3));
    assert!(!f.with_extension("part").exists());
    let mut b = FtsIndex::open_in_memory().unwrap();
    let ir = b.import_from(&f, ImportMode::Merge).unwrap();
    assert_eq!(ir, ImportReport { sessions_added: 2, sessions_updated: 0, sessions_skipped: 0, messages_upserted: 3 });
    assert_eq!(b.get_session("s2").unwrap().unwrap().title, "Second 😀");
    let h = b.search("المرحبا بالعالم", &SearchOptions::default()).unwrap();
    assert!(h.is_empty());
    let h = b.search("مرحبا بالعالم", &SearchOptions::default()).unwrap();
    assert_eq!(h[0].message_id, "m0");
    assert_eq!(b.find_in_session("s2", "backslash", 5).unwrap().len(), 1);
    b.integrity_check().unwrap();
    // re-import is idempotent
    let ir = b.import_from(&f, ImportMode::Merge).unwrap();
    assert_eq!((ir.sessions_updated, ir.messages_upserted), (2, 3));
    assert_eq!((b.session_count().unwrap(), b.message_count().unwrap()), (2, 3));
}

#[test]
fn export_filter_and_skip_existing() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("one.reevx");
    let mut a = FtsIndex::open_in_memory().unwrap();
    fill(&mut a);
    let r = a.export_to(&f, &ExportOptions { session_ids: Some(vec!["s2".into()]), created_at: 1, ..Default::default() }).unwrap();
    assert_eq!((r.sessions, r.messages), (1, 1));
    a.upsert_message(&MessageRec { message_id: "m2".into(), session_id: "s2".into(), seq: 0, role: "user".into(), ts: 0, text: "changed locally".into() }).unwrap();
    let ir = a.import_from(&f, ImportMode::SkipExistingSessions).unwrap();
    assert_eq!((ir.sessions_skipped, ir.messages_upserted), (1, 0));
    assert_eq!(a.search("changed", &SearchOptions::default()).unwrap().len(), 1);
    a.import_from(&f, ImportMode::Merge).unwrap();
    assert!(a.search("changed", &SearchOptions::default()).unwrap().is_empty());
}

fn exported() -> (tempfile::TempDir, std::path::PathBuf, String) {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("x.reevx");
    let mut a = FtsIndex::open_in_memory().unwrap();
    fill(&mut a);
    a.export_to(&f, &ExportOptions::default()).unwrap();
    let s = fs::read_to_string(&f).unwrap();
    (dir, f, s)
}

#[test]
fn corrupt_truncated_or_tampered_files_change_nothing() {
    let (dir, f, good) = exported();
    let mut b = FtsIndex::open_in_memory().unwrap();
    b.upsert_session(&SessionRec { session_id: "keep".into(), title: "k".into(), project: None, updated_at: 1 }).unwrap();
    let cases: Vec<(&str, String)> = vec![
        ("tampered text", good.replacen("الرد", "الرز", 1)),
        ("truncated", good[..good.len() - 40].to_string()),
        ("no trailer", good.lines().take(3).collect::<Vec<_>>().join("\n") + "\n"),
        ("garbage", "not json\n".to_string()),
        ("wrong format", good.replacen("reev-sessions-export", "other", 1)),
        ("newer version", good.replacen("\"version\":1", "\"version\":2", 1)),
        ("data after trailer", good.clone() + "{\"t\":\"session\",\"session_id\":\"z\",\"title\":\"\",\"project\":null,\"updated_at\":0}\n"),
        ("dropped line", good.lines().enumerate().filter(|(i, _)| *i != 3).map(|(_, l)| l).collect::<Vec<_>>().join("\n") + "\n"),
    ];
    for (name, body) in cases {
        let p = dir.path().join("bad.reevx");
        fs::write(&p, body).unwrap();
        let e = b.import_from(&p, ImportMode::Merge);
        assert!(matches!(e, Err(FtsError::BadExport(_))), "{name}: {e:?}");
        assert_eq!((b.session_count().unwrap(), b.message_count().unwrap()), (1, 0), "{name}");
    }
    assert_eq!(b.import_from(&f, ImportMode::Merge).unwrap().messages_upserted, 3);
}

#[test]
fn database_backup_is_a_consistent_openable_copy() {
    let dir = tempfile::tempdir().unwrap();
    let live = dir.path().join("live.sqlite");
    let mut a = FtsIndex::open(&live).unwrap();
    fill(&mut a);
    let dest = dir.path().join("bk/copy.sqlite");
    a.backup_database(&dest).unwrap();
    a.backup_database(&dest).unwrap();
    a.delete_session("s1").unwrap();
    let c = FtsIndex::open(&dest).unwrap();
    assert_eq!((c.session_count().unwrap(), c.message_count().unwrap()), (2, 3));
    assert_eq!(c.search("مرحبا", &SearchOptions::default()).unwrap().len(), 1);
    c.integrity_check().unwrap();
}

#[test]
fn compressed_export_roundtrips_with_the_same_plaintext_hash() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = FtsIndex::open_in_memory().unwrap();
    fill(&mut a);
    let plain = dir.path().join("plain.reevx");
    let comp = dir.path().join("comp.reevx");
    let rp = a.export_to(&plain, &ExportOptions { session_ids: None, created_at: 1, ..Default::default() }).unwrap();
    let rc = a.export_to(&comp, &ExportOptions { session_ids: None, created_at: 1, compress: Some(3), ..Default::default() }).unwrap();
    assert_eq!(rp.sha256, rc.sha256, "hash covers plaintext in both modes");
    assert!(rc.bytes < rp.bytes, "compressed file is smaller: {} vs {}", rc.bytes, rp.bytes);
    assert_eq!(&fs::read(&comp).unwrap()[..4], &[0x28, 0xB5, 0x2F, 0xFD], "zstd magic");

    let mut b = FtsIndex::open_in_memory().unwrap();
    let ri = b.import_from(&comp, ImportMode::Merge).unwrap();
    assert_eq!((ri.sessions_added, ri.messages_upserted), (2, 3));
    let hits = b.search("مرحبا", &SearchOptions::default()).unwrap();
    assert_eq!(hits.len(), 1);

    // a truncated compressed file is an import error, never a partial import
    let bytes = fs::read(&comp).unwrap();
    let cut = dir.path().join("cut.reevx");
    fs::write(&cut, &bytes[..bytes.len() - 7]).unwrap();
    let mut c = FtsIndex::open_in_memory().unwrap();
    assert!(c.import_from(&cut, ImportMode::Merge).is_err());
}
