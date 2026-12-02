//! Cross-implementation checks with Node (node:sqlite). Skipped with a notice if node is absent.
use reev_data::{db, migrate::checksum};
use std::path::PathBuf;
use std::process::Command;

fn node_ok() -> bool {
    Command::new("node").arg("-e").arg("require('node:sqlite')").output().map(|o| o.status.success()).unwrap_or(false)
}
fn t(p: &str) -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join(p) }

#[test]
fn rust_written_ledgers_verify_in_node() {
    if !node_ok() { eprintln!("SKIP: node:sqlite unavailable"); return; }
    let d = tempfile::tempdir().unwrap();
    let mut a = db::open(&d.path().join("t.sqlite"), 25).unwrap();
    db::migrate_tasks_index(&mut a, &d.path().join("bk"), true).unwrap();
    let mut b = db::open(&d.path().join("c.sqlite"), 25).unwrap();
    db::migrate_cli_store(&mut b, &d.path().join("bk")).unwrap();
    drop((a, b));
    let g = t("fixtures/golden-checksums.md");
    for (file, table, scopes) in [
        ("t.sqlite", "tasks_schema_migration", "tasks:base,tasks:controller-remote,tasks:source-server"),
        ("t.sqlite", "schema_migration", "project-storage"),
        ("c.sqlite", "schema_migration", "cli-store"),
    ] {
        let o = Command::new("node").arg(t("node/verify_ledger.mjs")).arg(d.path().join(file)).arg(table).arg(scopes).arg(&g).output().unwrap();
        assert!(o.status.success(), "{file}/{table}: {}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    }
}

fn schema_dump(p: &std::path::Path) -> Vec<String> {
    let c = rusqlite::Connection::open(p).unwrap();
    let mut st = c.prepare("SELECT type||':'||name||':'||tbl_name FROM sqlite_master WHERE name NOT LIKE 'sqlite_%' ORDER BY 1").unwrap();
    st.query_map([], |r| r.get(0)).unwrap().map(|x| x.unwrap()).collect()
}

#[test]
fn node_built_cli_db_opens_in_rust_with_zero_migrations_and_same_schema() {
    if !node_ok() { eprintln!("SKIP: node:sqlite unavailable"); return; }
    for mode in ["plain", "alias"] {
        let d = tempfile::tempdir().unwrap();
        let nodedb = d.path().join("node.sqlite");
        let o = Command::new("node").arg(t("node/build_cli_fixture.mjs")).arg(&nodedb).arg(mode).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let mut c = db::open(&nodedb, 25).unwrap();
        let r = db::migrate_cli_store(&mut c, &d.path().join("bk")).unwrap();
        assert!(r.applied.is_empty(), "{mode}: Rust must apply zero migrations on a Node-built DB, got {:?}", r.applied);
        assert!(r.backup.is_none());
        assert_eq!(r.aliased.len(), if mode == "alias" { 1 } else { 0 });
        // independent schema equivalence: Node-built vs Rust-built
        let mut rs = db::open(&d.path().join("rust.sqlite"), 25).unwrap();
        db::migrate_cli_store(&mut rs, &d.path().join("bk")).unwrap();
        drop((c, rs));
        assert_eq!(schema_dump(&nodedb), schema_dump(&d.path().join("rust.sqlite")), "{mode}");
        // Node reopens the Rust-touched DB unchanged
        let o = Command::new("node").arg(t("node/verify_ledger.mjs")).arg(&nodedb).arg("schema_migration").arg("cli-store").arg(t("fixtures/golden-checksums.md")).output().unwrap();
        if mode == "plain" { assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stdout)); }
    }
}

#[test]
fn utf8_sql_checksums_are_byte_based() {
    // 0020 carries non-ASCII text (len in bytes > chars); the golden table counts bytes.
    let s = std::fs::read_to_string(t("../migrations/cli-store/0020_provider_model_selection.sql")).unwrap();
    assert_eq!(s.len(), 18784);
    assert_ne!(s.chars().count(), s.len());
    assert_eq!(checksum(&s), "681180b4fcb497e13289b6970021678f24c975efdf3538777541105c5b2b444e");
}
