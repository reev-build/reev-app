//! Security pass: Rust-owned store files are owner-only, and error strings
//! never carry stored content.
#![cfg(unix)]
use reev_data::recall::{RecallLimits, RecallStore};
use std::os::unix::fs::PermissionsExt;

fn mode(p: &std::path::Path) -> u32 {
    std::fs::metadata(p).unwrap().permissions().mode() & 0o777
}

#[test]
fn recall_store_files_are_owner_only() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("recall");
    let db = dir.join("recall.sqlite");
    let s = RecallStore::open(&db, RecallLimits::default()).unwrap();
    s.put("s1", "k1", "api_key = \"0123456789abcdef0123\"").unwrap();
    assert_eq!(mode(&db), 0o600, "db file mode {:o}", mode(&db));
    assert_eq!(mode(&dir), 0o700, "store dir mode {:o}", mode(&dir));
    // generic db::open path hardens too (tasks-index etc.)
    let t = d.path().join("v2/tasks-index.sqlite");
    reev_data::db::open(&t, 100).unwrap();
    assert_eq!(mode(&t), 0o600);
    assert_eq!(mode(&t.parent().unwrap()), 0o700);
    // error strings carry ids and counts, never stored text
    let e = reev_data::db::open(&dir, 100).unwrap_err().to_string(); // a directory is not a database
    assert!(!e.contains("0123456789abcdef"), "error leaked stored content: {e}");
}
