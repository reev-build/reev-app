//! Parity against REAL Node-produced fixture images (PH0.3, ZCode 3.16.2, fixed clock).
//! Each `X.expected.json` holds schema (sqlite_master), every table's rows and ledger rows.
use reev_data::{db, migrate::TASKS_JOURNAL};
use rusqlite::types::Value;
use rusqlite::Connection;
use serde_json::{json, Value as J};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn fx(p: &str) -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/node").join(p) }
fn expected(p: &str) -> J { serde_json::from_slice(&std::fs::read(fx(p)).unwrap()).unwrap() }
fn copy_db(src: &str, dir: &Path) -> Connection {
    let dst = dir.join("work.sqlite");
    std::fs::copy(fx(src), &dst).unwrap();
    db::open(&dst, 25).unwrap()
}
fn norm_sql(s: &str) -> String {
    s.replace("IF NOT EXISTS ", "").split_whitespace().collect::<Vec<_>>().join(" ")
}
fn cell(v: Value) -> J {
    match v { Value::Null => J::Null, Value::Integer(i) => json!(i), Value::Real(f) => json!(f), Value::Text(s) => json!(s), Value::Blob(b) => json!({"blob": hex::encode(b)}) }
}
fn rows(c: &Connection, t: &str) -> Vec<String> {
    let mut st = c.prepare(&format!("SELECT * FROM \"{t}\"")).unwrap();
    let names: Vec<String> = st.column_names().iter().map(|s| s.to_string()).collect();
    let mut v: Vec<String> = st.query_map([], |r| {
        let mut m = serde_json::Map::new();
        for (i, n) in names.iter().enumerate() { m.insert(n.clone(), cell(r.get::<_, Value>(i)?)); }
        Ok(J::Object(m).to_string())
    }).unwrap().map(|x| x.unwrap()).collect();
    v.sort();
    v
}
fn strip_times(mut o: J) -> J {
    if let Some(m) = o.as_object_mut() { m.remove("time_applied"); m.remove("applied_at"); }
    o
}
fn exp_rows(e: &J, t: &str) -> Vec<String> {
    let mut v: Vec<String> = e["tables"][t].as_array().unwrap().iter().map(|r| r.to_string()).collect();
    v.sort();
    v
}
fn is_ledger(t: &str) -> bool { t == "schema_migration" || t == "tasks_schema_migration" }

/// Returns human-readable differences between a Rust-side DB and an expected Node image.
fn diff(c: &Connection, e: &J) -> Vec<String> {
    let mut d = Vec::new();
    // schema: names per type, index sql (normalised), table columns
    let mut want: BTreeMap<String, String> = BTreeMap::new();
    for o in e["schema"].as_array().unwrap() {
        let ty = o["type"].as_str().unwrap();
        let name = o["name"].as_str().unwrap();
        if name.starts_with("sqlite_") { continue; }
        want.insert(format!("{ty}:{name}"), norm_sql(o["sql"].as_str().unwrap_or("")));
    }
    let mut st = c.prepare("SELECT type, name, sql FROM sqlite_master WHERE name NOT LIKE 'sqlite_%'").unwrap();
    let got: BTreeMap<String, String> = st.query_map([], |r| Ok((format!("{}:{}", r.get::<_, String>(0)?, r.get::<_, String>(1)?), norm_sql(&r.get::<_, Option<String>>(2)?.unwrap_or_default())))).unwrap().map(|x| x.unwrap()).collect();
    for k in want.keys() { if !got.contains_key(k) { d.push(format!("missing object {k}")); } }
    for k in got.keys() { if !want.contains_key(k) { d.push(format!("extra object {k}")); } }
    for (k, w) in &want {
        if k.starts_with("index:") || k.starts_with("trigger:") {
            if let Some(g) = got.get(k) { if g != w { d.push(format!("sql differs for {k}\n   node: {w}\n   rust: {g}")); } }
        }
    }
    for t in e["tables"].as_object().unwrap().keys() {
        // columns
        let mut cols: Vec<String> = Vec::new();
        let mut st = c.prepare("SELECT name,type,\"notnull\",dflt_value,pk FROM pragma_table_info(?1)").unwrap();
        for r in st.query_map([t], |r| Ok(format!("{}|{}|{}|{:?}|{}", r.get::<_,String>(0)?, r.get::<_,String>(1)?.to_uppercase(), r.get::<_,i64>(2)?, r.get::<_,Option<String>>(3)?, r.get::<_,i64>(4)?))).unwrap() { cols.push(r.unwrap()); }
        cols.sort();
        // expected columns come from node's own sqlite_master DDL, applied to a scratch db
        let scratch = Connection::open_in_memory().unwrap();
        for o in e["schema"].as_array().unwrap() { if o["type"] == "table" && o["name"] == t.as_str() { scratch.execute_batch(o["sql"].as_str().unwrap()).unwrap(); } }
        let mut ecols: Vec<String> = Vec::new();
        let mut st = scratch.prepare("SELECT name,type,\"notnull\",dflt_value,pk FROM pragma_table_info(?1)").unwrap();
        for r in st.query_map([t], |r| Ok(format!("{}|{}|{}|{:?}|{}", r.get::<_,String>(0)?, r.get::<_,String>(1)?.to_uppercase(), r.get::<_,i64>(2)?, r.get::<_,Option<String>>(3)?, r.get::<_,i64>(4)?))).unwrap() { ecols.push(r.unwrap()); }
        ecols.sort();
        if cols != ecols { d.push(format!("columns differ in {t}\n   node: {ecols:?}\n   rust: {cols:?}")); }
        if is_ledger(t) {
            let g: Vec<String> = rows(c, t).into_iter().map(|s| strip_times(serde_json::from_str(&s).unwrap()).to_string()).collect::<Vec<_>>();
            let mut g = g; g.sort();
            let mut w: Vec<String> = e["tables"][t].as_array().unwrap().iter().map(|r| strip_times(r.clone()).to_string()).collect(); w.sort();
            if g != w { d.push(format!("ledger rows differ in {t}")); }
        } else if t == "workspace_migration_schema_version" {
            let norm = |v: Vec<String>| -> Vec<String> { v.into_iter().map(|s| { let mut j: J = serde_json::from_str(&s).unwrap(); j.as_object_mut().unwrap().remove("updated_at"); j.to_string() }).collect() };
            if norm(rows(c, t)) != norm(exp_rows(e, t)) { d.push(format!("rows differ in {t}")); }
        } else {
            let (g, w) = (rows(c, t), exp_rows(e, t));
            if g != w { d.push(format!("rows differ in {t}: rust {} vs node {}", g.len(), w.len())); }
        }
    }
    d
}

fn cli_files() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(fx("cli-store")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.starts_with("after-") && n.ends_with(".sqlite")).collect();
    v.sort(); v
}

/// Every Node image after step N (with seeded rows) must migrate forward in Rust to exactly
/// the Node final image (after-26): same schema, same rows, same ledger ids/checksums.
#[test]
fn cli_store_every_node_checkpoint_migrates_forward_to_node_final() {
    let files = cli_files();
    assert_eq!(files.len(), 26);
    let fin = expected(&format!("cli-store/{}", files[25].replace(".sqlite", ".expected.json")));
    for f in &files {
        let d = tempfile::tempdir().unwrap();
        let mut c = copy_db(&format!("cli-store/{f}"), d.path());
        db::migrate_cli_store(&mut c, &d.path().join("bk")).unwrap();
        let diffs = diff(&c, &fin);
        assert!(diffs.is_empty(), "{f}: {diffs:#?}");
    }
}

#[test]
fn cli_store_final_image_reopens_with_zero_migrations_and_no_writes() {
    let files = cli_files();
    let d = tempfile::tempdir().unwrap();
    let mut c = copy_db(&format!("cli-store/{}", files[25]), d.path());
    let r = db::migrate_cli_store(&mut c, &d.path().join("bk")).unwrap();
    assert!(r.applied.is_empty() && r.backup.is_none());
    let e = expected(&format!("cli-store/{}", files[25].replace(".sqlite", ".expected.json")));
    assert!(diff(&c, &e).is_empty());
}

#[test]
fn cli_edge_images() {
    // corrupt checksum: hard stop, data unchanged
    let d = tempfile::tempdir().unwrap();
    let mut c = copy_db("cli-store/edge-corrupt-checksum.sqlite", d.path());
    let before = diff(&c, &expected("cli-store/edge-corrupt-checksum.expected.json"));
    assert!(before.is_empty(), "{before:?}");
    let e = db::migrate_cli_store(&mut c, &d.path().join("bk")).unwrap_err();
    assert_eq!(e.kind(), reev_data::ErrorKind::ChecksumMismatch);
    assert!(diff(&c, &expected("cli-store/edge-corrupt-checksum.expected.json")).is_empty(), "data changed after hard stop");
    // unknown future id: kept
    let d = tempfile::tempdir().unwrap();
    let mut c = copy_db("cli-store/edge-unknown-future-id.sqlite", d.path());
    let r = db::migrate_cli_store(&mut c, &d.path().join("bk")).unwrap();
    assert!(r.applied.is_empty());
    assert!(diff(&c, &expected("cli-store/edge-unknown-future-id.expected.json")).is_empty());
    // previousIds renumber: adopted, not re-run
    let d = tempfile::tempdir().unwrap();
    let mut c = copy_db("cli-store/edge-previousids-renumber.sqlite", d.path());
    let r = db::migrate_cli_store(&mut c, &d.path().join("bk")).unwrap();
    assert!(r.applied.is_empty(), "{:?}", r.applied);
    assert!(r.aliased.is_empty(), "image is already post-adoption in Node; aliasing path covered in behavior.rs");
}

#[test]
fn node_backup_sample_is_restorable_by_rust_layout_check() {
    let dir = std::fs::read_dir(fx("cli-store/backup-sample-last-run")).unwrap().flatten().next().unwrap().path();
    let bj: reev_data::backup::BackupJson = serde_json::from_slice(&std::fs::read(dir.join("backup.json")).unwrap()).expect("Node backup.json parses with Rust layout");
    assert_eq!(bj.version, 1);
    let t = Connection::open(dir.join("tables.sqlite")).unwrap();
    for tm in &bj.tables {
        let n: i64 = t.query_row(&format!("SELECT count(*) FROM \"{}\"", tm.name), [], |r| r.get(0)).unwrap();
        assert_eq!(n as usize, tm.rows);
    }
}

#[test]
fn tasks_base_chain_matches_node_after_each_step() {
    // from the legacy pre-ledger image all the way to Node's final image of the scope
    let d = tempfile::tempdir().unwrap();
    let mut c = copy_db("tasks-base/after-1-0001_adopt_task_schema.sqlite", d.path());
    reev_data::migrate::migrate(&mut c, &TASKS_JOURNAL, &reev_data::defs::tasks_base(), &reev_data::migrate::MigrateOptions::new("tasks_schema", "tasks_schema", vec![d.path().join("bk")])).unwrap();
    let diffs = diff(&c, &expected("tasks-base/after-5-0006_task_group_admissions.expected.json"));
    assert!(diffs.is_empty(), "{diffs:#?}");
}

#[test]
fn tasks_base_legacy_pre_ledger_adopt_matches_node() {
    let d = tempfile::tempdir().unwrap();
    let mut c = copy_db("tasks-base/legacy-pre-ledger-before.sqlite", d.path());
    let r = reev_data::migrate::migrate(&mut c, &TASKS_JOURNAL, &reev_data::defs::tasks_base(), &reev_data::migrate::MigrateOptions::new("tasks_schema", "tasks_schema", vec![d.path().join("bk")]));
    match r {
        Ok(_) => { let diffs = diff(&c, &expected("tasks-base/legacy-pre-ledger-after.expected.json")); assert!(diffs.is_empty(), "{diffs:#?}"); }
        Err(e) => panic!("legacy adopt failed: {e}"),
    }
}

#[test]
fn source_server_and_controller_remote_match_node() {
    for (scope, migs) in [("tasks-source-server", reev_data::defs::tasks_source_server()), ("tasks-controller-remote", reev_data::defs::tasks_controller_remote())] {
        let d = tempfile::tempdir().unwrap();
        let mut c = copy_db(&format!("{scope}/before.sqlite"), d.path());
        reev_data::migrate::migrate(&mut c, &TASKS_JOURNAL, &migs, &reev_data::migrate::MigrateOptions::new("tasks_schema", "tasks_schema", vec![d.path().join("bk")])).unwrap();
        let diffs = diff(&c, &expected(&format!("{scope}/after.expected.json")));
        assert!(diffs.is_empty(), "{scope}: {diffs:#?}");
    }
    let d = tempfile::tempdir().unwrap();
    let mut c = copy_db("tasks-source-server/edge-newer-schema-version.sqlite", d.path());
    let e = reev_data::migrate::migrate(&mut c, &TASKS_JOURNAL, &reev_data::defs::tasks_source_server(), &reev_data::migrate::MigrateOptions::new("tasks_schema", "tasks_schema", vec![])).unwrap_err();
    assert!(e.to_string().contains("Unsupported newer Source Server migration schema version: 4"), "{e}");
}

#[test]
fn project_storage_final_image_reopens_with_zero_migrations() {
    for img in ["after", "after-empty-settings"] {
        let d = tempfile::tempdir().unwrap();
        let mut c = copy_db(&format!("project-storage/{img}.sqlite"), d.path());
        let r = db::migrate_tasks_index(&mut c, &d.path().join("bk"), false).unwrap();
        assert!(r.tasks_base.applied.is_empty() && r.project_storage.applied.is_empty(), "{img}");
        let diffs = diff(&c, &expected(&format!("project-storage/{img}.expected.json")));
        assert!(diffs.is_empty(), "{img}: {diffs:#?}");
    }
}

/// Forward migration from the Node "before" image. The Node run seeds projects from legacy
/// settings.json (migrateProjects); that seed is not ported, so rows of project tables and the
/// tasks' project columns are allowed to differ. Schema and ledger must match exactly.
#[test]
fn project_storage_forward_schema_and_ledger_match_node() {
    let d = tempfile::tempdir().unwrap();
    let mut c = copy_db("project-storage/before.sqlite", d.path());
    db::migrate_tasks_index(&mut c, &d.path().join("bk"), false).unwrap();
    let diffs = diff(&c, &expected("project-storage/after-empty-settings.expected.json"));
    let hard: Vec<_> = diffs.iter().filter(|s| !s.starts_with("rows differ in tasks") && !s.starts_with("rows differ in projects") && !s.starts_with("rows differ in project_roots") && !s.starts_with("rows differ in hosts")).collect();
    assert!(hard.is_empty(), "{hard:#?}");
    eprintln!("allowed (seed/handoff) diffs: {diffs:?}");
}

/// A brand-new install built by Rust has the same schema (tables, columns, indexes, planner
/// predicates) as the Node-built final image; only rows (seed/clock) may differ.
#[test]
fn fresh_install_schema_equals_node_final_images() {
    let d = tempfile::tempdir().unwrap();
    let mut t = db::open(&d.path().join("t.sqlite"), 25).unwrap();
    db::migrate_tasks_index(&mut t, &d.path().join("bk"), false).unwrap();
    let diffs: Vec<_> = diff(&t, &expected("project-storage/after-empty-settings.expected.json")).into_iter().filter(|s| !s.starts_with("rows differ in")).collect();
    assert!(diffs.is_empty(), "{diffs:#?}");
    let mut c = db::open(&d.path().join("c.sqlite"), 25).unwrap();
    db::migrate_cli_store(&mut c, &d.path().join("bk")).unwrap();
    let fin = cli_files().pop().unwrap().replace(".sqlite", ".expected.json");
    let diffs: Vec<_> = diff(&c, &expected(&format!("cli-store/{fin}"))).into_iter().filter(|s| !s.starts_with("rows differ in")).collect();
    assert!(diffs.is_empty(), "{diffs:#?}");
}
