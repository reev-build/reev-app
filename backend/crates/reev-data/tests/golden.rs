//! G1 golden parity: 37 frozen migrations verified against the Node-generated golden table.
use reev_data::{db, defs, migrate::*};
use rusqlite::Connection;
use std::collections::BTreeMap;

const GOLDEN: &str = include_str!("fixtures/golden-checksums.md");

/// scope heading -> id -> sha256, parsed from the markdown table.
fn golden() -> BTreeMap<String, BTreeMap<String, String>> {
    let mut out: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut scope = String::new();
    for line in GOLDEN.lines() {
        if let Some(h) = line.strip_prefix("## ") {
            scope = h.trim().to_string();
        } else if line.starts_with("| ") && line.contains('`') && !scope.is_empty() {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            // | id | previousIds | appVersion | bytes | `sha` | check |
            let id = cells[1].to_string();
            let sha = cells[5].trim_matches('`').to_string();
            assert_eq!(cells[6], "OK", "golden row not OK: {line}");
            out.entry(scope.clone()).or_default().insert(id, sha);
        }
    }
    out
}

fn scopes() -> Vec<(&'static str, Vec<Migration>)> {
    vec![
        ("tasks:base", defs::tasks_base()),
        ("tasks:controller-remote", defs::tasks_controller_remote()),
        ("tasks:source-server", defs::tasks_source_server()),
        ("cli-store", defs::cli_store()),
        ("project-storage", defs::project_storage()),
    ]
}

#[test]
fn golden_table_has_37() {
    let g = golden();
    assert_eq!(g.values().map(|m| m.len()).sum::<usize>(), 37);
}

/// Way 1: sha256(sql.trim()) of the embedded byte-exact SQL equals the golden value.
#[test]
fn way1_embedded_sql_checksums_match_golden() {
    let g = golden();
    let mut n = 0;
    for (scope, migs) in scopes() {
        let gs = &g[scope];
        assert_eq!(gs.len(), migs.len(), "{scope} count");
        for m in migs {
            assert_eq!(&m.checksum(), gs.get(m.id).unwrap_or_else(|| panic!("{} missing", m.id)), "{scope}/{}", m.id);
            n += 1;
        }
    }
    assert_eq!(n, 37);
}

/// Way 2: run the real migrator on a fresh database and compare what it wrote to the ledger.
#[test]
fn way2_ledger_rows_written_by_migrator_match_golden() {
    let g = golden();
    let dir = tempfile::tempdir().unwrap();
    let mut t = db::open(&dir.path().join("t.sqlite"), 25).unwrap();
    db::migrate_tasks_index(&mut t, &dir.path().join("bk"), true).unwrap();
    let mut c = db::open(&dir.path().join("c.sqlite"), 25).unwrap();
    db::migrate_cli_store(&mut c, &dir.path().join("bk")).unwrap();

    let read = |conn: &Connection, table: &str| -> BTreeMap<String, String> {
        let mut st = conn.prepare(&format!("SELECT id, checksum FROM \"{table}\"")).unwrap();
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|x| x.unwrap()).collect()
    };
    let tasks = read(&t, "tasks_schema_migration");
    let mut expect_tasks = BTreeMap::new();
    // ids repeat across scopes (0004 twice with different names) but ledger ids are distinct.
    for s in ["tasks:base", "tasks:controller-remote", "tasks:source-server"] {
        expect_tasks.extend(g[s].clone());
    }
    assert_eq!(tasks, expect_tasks);
    assert_eq!(read(&t, "schema_migration"), g["project-storage"]);
    assert_eq!(read(&c, "schema_migration"), g["cli-store"]);
}

#[test]
fn golden_copies_are_identical() {
    // skeleton copy, regenerated copy, and the original must agree byte for byte.
    assert_eq!(GOLDEN, include_str!("../../../tests/golden/golden-checksums.md"));
}

#[test]
fn checksum_trim_semantics() {
    assert_eq!(checksum("  a\n"), checksum("a"));
    assert_ne!(checksum("a b"), checksum("a  b")); // interior bytes count
    assert_eq!(checksum("\u{feff}a"), checksum("a")); // JS trim strips BOM
}
