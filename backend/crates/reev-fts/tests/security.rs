//! Security pass: index/export permissions, secret handling on export,
//! error strings free of message content.
#![cfg(unix)]
use reev_fts::*;
use reev_fts::export::redact_secret_lines as redact_lines;
use std::os::unix::fs::PermissionsExt;

fn mode(p: &std::path::Path) -> u32 {
    std::fs::metadata(p).unwrap().permissions().mode() & 0o777
}

const SECRET: &str = "sk-ant-api03-0123456789abcdefzzzz";

fn seeded(dir: &std::path::Path) -> FtsIndex {
    let mut ix = FtsIndex::open(&dir.join("fts.sqlite")).unwrap();
    ix.upsert_session(&SessionRec { session_id: "s1".into(), title: "t".into(), project: None, updated_at: 1 }).unwrap();
    ix.upsert_message(&MessageRec { message_id: "m1".into(), session_id: "s1".into(), seq: 1, role: "user".into(), ts: 1, text: format!("use this token: {SECRET} please").into() }).unwrap();
    ix.upsert_message(&MessageRec { message_id: "m2".into(), session_id: "s1".into(), seq: 2, role: "user".into(), ts: 2, text: "رسالة عادية بلا أسرار".into() }).unwrap();
    ix
}

#[test]
fn index_files_are_owner_only() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("idx");
    let _ix = seeded(&dir);
    assert_eq!(mode(&dir.join("fts.sqlite")), 0o600);
    assert_eq!(mode(&dir), 0o700);
}

#[test]
fn export_file_is_owner_only() {
    let d = tempfile::tempdir().unwrap();
    let ix = seeded(&d.path().join("idx"));
    let f = d.path().join("out.reevx");
    ix.export_to(&f, &ExportOptions { session_ids: None, created_at: 1, compress: None, ..Default::default() }).unwrap();
    assert_eq!(mode(&f), 0o600, "export mode {:o}", mode(&f));
}

#[test]
fn secret_scan_and_redaction_never_emit_the_secret() {
    let d = tempfile::tempdir().unwrap();
    let ix = seeded(&d.path().join("idx"));
    // scan reports locations and pattern kinds only
    let hits = ix.scan_secrets(None).unwrap();
    assert_eq!(hits.len(), 1);
    let rendered = format!("{hits:?}");
    assert!(!rendered.contains(SECRET), "scan finding leaked the secret: {rendered}");
    // redaction removes the line and keeps the other message
    let red = redact_lines(&format!("use this token: {SECRET} please")).unwrap();
    assert!(!red.contains(SECRET));
    assert!(red.contains("line removed"));
    assert!(redact_lines("رسالة عادية").is_none());
}

#[test]
fn import_errors_do_not_embed_file_content() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("bad.reevx");
    std::fs::write(&f, format!("{{\"not\":\"an export\",\"secret\":\"{SECRET}\"}}\n")).unwrap();
    let mut ix = FtsIndex::open(&d.path().join("i/fts.sqlite")).unwrap();
    let e = ix.import_from(&f, ImportMode::Merge).unwrap_err().to_string();
    assert!(!e.contains(SECRET), "import error embedded file content: {e}");
}
