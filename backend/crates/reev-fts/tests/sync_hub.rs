use reev_fts::hub::*;
use reev_fts::*;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::Path;

const KEY: &str = "AKIAIOSFODNN7EXAMPLE";

fn cli_store(dir: &Path) -> std::path::PathBuf {
    let p = dir.join("db.sqlite");
    let mut c = Connection::open(&p).unwrap();
    reev_data::db::migrate_cli_store(&mut c, &dir.join("bk")).unwrap();
    p
}
fn add_session(c: &Connection, id: &str, title: &str, upd: i64) {
    c.execute(
        "insert into session(id,project_id,slug,directory,title,version,time_created,time_updated) values(?1,'proj',?1,'/d',?2,'1',1,?3)",
        rusqlite::params![id, title, upd],
    )
    .unwrap();
}
fn add_msg(c: &Connection, sid: &str, mid: &str, seq: i64, role: &str, ts: i64, parts: &[&str]) {
    c.execute("insert into message(id,session_id,time_created,time_updated,data,sequence) values(?1,?2,?3,?3,?4,?5)", rusqlite::params![mid, sid, ts, json!({"role": role}).to_string(), seq]).unwrap();
    for (i, d) in parts.iter().enumerate() {
        c.execute("insert into part(id,message_id,session_id,time_created,time_updated,data,sequence) values(?1,?2,?3,?4,?4,?5,?6)", rusqlite::params![format!("{mid}-p{i}"), mid, sid, ts, d, i as i64]).unwrap();
    }
}
fn text(t: &str) -> String {
    json!({"type": "text", "text": t}).to_string()
}

fn seeded() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let p = cli_store(dir.path());
    let c = Connection::open(&p).unwrap();
    add_session(&c, "s1", "إصلاح الدفع", 100);
    add_session(&c, "s2", "Parser work", 200);
    add_msg(&c, "s1", "m1", 0, "user", 10, &[&text("عايز أصلح مشكلة الدفع"), &text("تفاصيل إضافية")]);
    add_msg(&c, "s1", "m2", 1, "assistant", 11, &[&json!({"type":"tool","tool":"bash","state":{"output":"hidden words"}}).to_string(), &text("تمام هنبدأ")]);
    add_msg(&c, "s1", "m3", 2, "assistant", 12, &[&json!({"type":"tool","tool":"bash"}).to_string()]);
    add_msg(&c, "s2", "m4", 0, "user", 20, &[&text("refactor the parser"), "{not json"]);
    (dir, p)
}

#[test]
fn sync_indexes_text_parts_only_and_is_incremental() {
    let (_d, p) = seeded();
    let cli = reev_data::db::open_cli_store_read_only(&p).unwrap();
    let mut ix = FtsIndex::open_in_memory().unwrap();
    let r = ix.sync_from_cli(&cli, true).unwrap();
    assert_eq!((r.sessions_seen, r.sessions_reindexed, r.messages_indexed, r.parts_skipped_bad_json), (2, 2, 3, 1));
    assert_eq!(ix.message_count().unwrap(), 3, "message with only a tool part is not indexed");
    let o = SearchOptions::default();
    assert!(ix.search("hidden", &o).unwrap().is_empty(), "tool output is not indexed");
    // ta marbuta is folded by default, so either spelling finds the message carrying the other
    let h = ix.search("اضافيه", &o).unwrap();
    assert_eq!(h[0].message_id, "m1", "ta marbuta folded by default");
    let h = ix.search("اضافية", &o).unwrap();
    assert_eq!(h[0].message_id, "m1");
    assert_eq!(h[0].role, "user");
    assert_eq!(ix.search("الدفع", &o).unwrap().len(), 1);
    assert_eq!(ix.search_sessions("اصلاح", 5).unwrap()[0].session_id, "s1");
    assert_eq!(ix.get_session("s1").unwrap().unwrap().project.as_deref(), Some("proj"));
    // second run: nothing changed
    let r = ix.sync_from_cli(&cli, true).unwrap();
    assert_eq!((r.sessions_reindexed, r.sessions_unchanged), (0, 2));
}

#[test]
fn sync_picks_up_new_edited_and_deleted_data() {
    let (_d, p) = seeded();
    let mut ix = FtsIndex::open_in_memory().unwrap();
    {
        let cli = reev_data::db::open_cli_store_read_only(&p).unwrap();
        ix.sync_from_cli(&cli, true).unwrap();
    }
    let w = Connection::open(&p).unwrap();
    add_msg(&w, "s2", "m5", 1, "assistant", 21, &[&text("done with the lexer")]);
    w.execute("update session set time_updated=300 where id='s2'", []).unwrap();
    w.execute("update part set data=?1 where id='m1-p0'", [text("نص جديد بالكامل")]).unwrap();
    w.execute("update part set time_updated=999 where id='m1-p0'", []).unwrap();
    w.execute("delete from message where id='m2'", []).unwrap();
    let cli = reev_data::db::open_cli_store_read_only(&p).unwrap();
    let r = ix.sync_from_cli(&cli, true).unwrap();
    assert_eq!(r.sessions_reindexed, 2, "{r:?}");
    let o = SearchOptions::default();
    assert_eq!(ix.search("lexer", &o).unwrap().len(), 1);
    assert_eq!(ix.search("جديد", &o).unwrap().len(), 1);
    assert!(ix.search("مشكلة", &o).unwrap().is_empty(), "old text gone");
    assert!(ix.search("هنبدأ", &o).unwrap().is_empty(), "deleted message gone from the index");
    // soft-delete and hard-delete a session
    w.execute("update session set time_deleted=5 where id='s1'", []).unwrap();
    let r = ix.sync_from_cli(&cli, true).unwrap();
    assert_eq!(r.sessions_pruned, 1);
    assert!(ix.get_session("s1").unwrap().is_none());
    ix.integrity_check().unwrap();
    // prune=false keeps it
    let (_d2, p2) = seeded();
    let mut ix2 = FtsIndex::open_in_memory().unwrap();
    ix2.sync_from_cli(&reev_data::db::open_cli_store_read_only(&p2).unwrap(), true).unwrap();
    Connection::open(&p2).unwrap().execute("update session set time_deleted=5 where id='s1'", []).unwrap();
    let r = ix2.sync_from_cli(&reev_data::db::open_cli_store_read_only(&p2).unwrap(), false).unwrap();
    assert_eq!(r.sessions_pruned, 0);
    assert!(ix2.get_session("s1").unwrap().is_some());
}

#[test]
fn sync_never_writes_the_cli_store() {
    let (_d, p) = seeded();
    let before = std::fs::read(&p).unwrap();
    let cli = reev_data::db::open_cli_store_read_only(&p).unwrap();
    let mut ix = FtsIndex::open_in_memory().unwrap();
    ix.sync_from_cli(&cli, true).unwrap();
    // read-only connection: a write attempt must fail
    assert!(cli.execute("delete from session", []).is_err());
    drop(cli);
    assert_eq!(std::fs::read(&p).unwrap().len(), before.len());
}

fn hub(dir: &Path, cli: Option<std::path::PathBuf>) -> Hub {
    Hub::open(HubConfig { fts_db: dir.join("data/fts.sqlite"), cli_db: cli, export_dir: dir.join("exports"), backup_dir: dir.join("backups"), engine_sessions: None, feed: Default::default() }).unwrap()
}
fn ok(h: &mut Hub, m: &str, p: Value) -> Value {
    h.call_at(m, &p, 1000).unwrap_or_else(|e| panic!("{m}: {e:?}"))
}
fn err(h: &mut Hub, m: &str, p: Value) -> HubError {
    h.call_at(m, &p, 1000).unwrap_err()
}

#[test]
fn hub_search_find_status_end_to_end() {
    let (d, p) = seeded();
    let mut h = hub(d.path(), Some(p));
    let s = ok(&mut h, "search.sync", json!({}));
    assert_eq!(s["sessionsReindexed"], 2);
    let st = ok(&mut h, "search.status", json!({}));
    assert_eq!((st["sessions"].clone(), st["messages"].clone(), st["cliStoreConfigured"].clone()), (json!(2), json!(3), json!(true)));
    let r = ok(&mut h, "search.messages", json!({"query": "الدفع", "limit": 5}));
    assert_eq!(r["hits"][0]["messageId"], "m1");
    assert!(r["hits"][0]["highlights"][0].is_array());
    let r = ok(&mut h, "search.messages", json!({"query": "parser", "projectId": "nope"}));
    assert_eq!(r["hits"].as_array().unwrap().len(), 0);
    let r = ok(&mut h, "search.sessions", json!({"query": "pars"}));
    assert_eq!(r["sessions"][0]["sessionId"], "s2");
    let r = ok(&mut h, "search.findInSession", json!({"sessionId": "s1", "query": "تفاصيل"}));
    assert_eq!(r["matches"].as_array().unwrap().len(), 1);
    assert_eq!(r["truncated"], false);
    let r = ok(&mut h, "search.findInSession", json!({"sessionId": "s1", "query": "ا", "max": 2}));
    assert_eq!((r["matches"].as_array().unwrap().len(), r["truncated"].clone()), (2, json!(true)));
}

#[test]
fn hub_param_validation_and_errors() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = hub(dir.path(), None);
    assert_eq!(err(&mut h, "search.messages", json!({})).code, "bad_params");
    assert_eq!(err(&mut h, "search.messages", json!({"query": 5})).code, "bad_params");
    assert_eq!(err(&mut h, "search.messages", json!({"query": "a", "limit": "x"})).code, "bad_params");
    assert_eq!(err(&mut h, "search.messages", json!([1])).code, "bad_params");
    assert_eq!(err(&mut h, "nope.method", json!({})).code, "unknown_method");
    assert_eq!(err(&mut h, "search.sync", json!({})).code, "no_cli_store");
    // limits are clamped, not rejected
    ok(&mut h, "search.messages", json!({"query": "a", "limit": 100000, "offset": -5}));
    assert_eq!(err(&mut h, "export.create", json!({"name": "x", "secrets": "maybe"})).code, "bad_params");
    for bad in ["../evil", "a/b", ".hidden", "", "a\\b", "x y"] {
        assert_eq!(err(&mut h, "export.create", json!({"name": bad})).code, "bad_params", "{bad}");
        assert_eq!(err(&mut h, "export.import", json!({"name": bad})).code, "bad_params", "{bad}");
        assert_eq!(err(&mut h, "backup.create", json!({"name": bad})).code, "bad_params", "{bad}");
    }
    assert_eq!(err(&mut h, "export.import", json!({"name": "missing"})).code, "not_found");
    assert!(METHODS.iter().all(|m| !m.params.is_empty()));
    let names: Vec<_> = METHODS.iter().map(|m| m.name).collect();
    assert_eq!(names.len(), 9);
}

#[test]
fn export_secret_policies() {
    let (d, p) = seeded();
    {
        let w = Connection::open(&p).unwrap();
        add_msg(&w, "s2", "m9", 5, "user", 30, &[&text(&format!("use key {KEY} please\nsecond line ok"))]);
        w.execute("update session set time_updated=400 where id='s2'", []).unwrap();
    }
    let mut h = hub(d.path(), Some(p));
    ok(&mut h, "search.sync", json!({}));
    // default: block, nothing written, details name the message but not the secret
    let e = err(&mut h, "export.create", json!({"name": "a"}));
    assert_eq!(e.code, "secrets_found");
    let j = e.to_json().to_string();
    assert!(j.contains("m9") && j.contains("aws-access-key") && !j.contains(KEY));
    assert!(!d.path().join("exports/a.reevx").exists());
    // a session without secrets exports fine under block
    let r = ok(&mut h, "export.create", json!({"name": "s1only", "sessionIds": ["s1"]}));
    assert_eq!((r["sessions"].clone(), r["messages"].clone()), (json!(1), json!(2)));
    // redactLines
    let r = ok(&mut h, "export.create", json!({"name": "red", "secrets": "redactLines"}));
    assert_eq!((r["redactedMessages"].clone(), r["excludedMessages"].clone(), r["messages"].clone()), (json!(1), json!(0), json!(4)));
    let body = std::fs::read_to_string(d.path().join("exports/red.reevx")).unwrap();
    assert!(!body.contains(KEY) && body.contains("second line ok") && body.contains("line removed"));
    // excludeMessages
    let r = ok(&mut h, "export.create", json!({"name": "exc", "secrets": "excludeMessages"}));
    assert_eq!((r["excludedMessages"].clone(), r["messages"].clone()), (json!(1), json!(3)));
    assert!(!std::fs::read_to_string(d.path().join("exports/exc.reevx")).unwrap().contains(KEY));
    // allow is explicit
    ok(&mut h, "export.create", json!({"name": "all", "secrets": "allow"}));
    assert!(std::fs::read_to_string(d.path().join("exports/all.reevx")).unwrap().contains(KEY));
    let l = ok(&mut h, "export.list", json!({}));
    assert_eq!(l["files"].as_array().unwrap().len(), 4);
}

#[test]
fn secret_in_title_is_blocked_or_redacted() {
    let dir = tempfile::tempdir().unwrap();
    let p = cli_store(dir.path());
    {
        let c = Connection::open(&p).unwrap();
        add_session(&c, "t1", &format!("deploy with {KEY}"), 1);
        add_msg(&c, "t1", "tm1", 0, "user", 1, &[&text("clean message")]);
    }
    let mut h = hub(dir.path(), Some(p));
    ok(&mut h, "search.sync", json!({}));
    let e = err(&mut h, "export.create", json!({"name": "t"}));
    assert_eq!(e.code, "secrets_found");
    assert!(e.details.as_ref().unwrap()[0]["messageId"].is_null());
    assert!(!e.to_json().to_string().contains(KEY));
    ok(&mut h, "export.create", json!({"name": "t", "secrets": "redactLines"}));
    let body = std::fs::read_to_string(dir.path().join("exports/t.reevx")).unwrap();
    assert!(!body.contains(KEY) && body.contains("title removed"));
}

#[test]
fn export_import_backup_through_the_hub() {
    let (d, p) = seeded();
    let mut a = hub(d.path(), Some(p));
    ok(&mut a, "search.sync", json!({}));
    let r = ok(&mut a, "export.create", json!({"name": "mine"}));
    assert_eq!(r["name"], "mine.reevx");
    let d2 = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d2.path().join("exports")).unwrap();
    std::fs::copy(d.path().join("exports/mine.reevx"), d2.path().join("exports/mine.reevx")).unwrap();
    let mut b = hub(d2.path(), None);
    let i = ok(&mut b, "export.import", json!({"name": "mine"}));
    assert_eq!((i["sessionsAdded"].clone(), i["messagesUpserted"].clone()), (json!(2), json!(3)));
    let i = ok(&mut b, "export.import", json!({"name": "mine.reevx", "mode": "skipExisting"}));
    assert_eq!((i["sessionsSkipped"].clone(), i["messagesUpserted"].clone()), (json!(2), json!(0)));
    assert_eq!(ok(&mut b, "search.messages", json!({"query": "الدفع"}))["hits"][0]["messageId"], "m1");
    // corrupt file
    let f = d2.path().join("exports/mine.reevx");
    let s = std::fs::read_to_string(&f).unwrap().replacen("تمام", "تمأم", 1);
    std::fs::write(d2.path().join("exports/bad.reevx"), s).unwrap();
    assert_eq!(err(&mut b, "export.import", json!({"name": "bad"})).code, "bad_export");
    let bk = ok(&mut b, "backup.create", json!({"name": "snap"}));
    assert_eq!(bk["name"], "snap.sqlite");
    assert!(bk["bytes"].as_u64().unwrap() > 0);
    assert!(d2.path().join("backups/snap.sqlite").exists());
    assert!(ok(&mut b, "backup.create", json!({}))["name"].as_str().unwrap().starts_with("fts-1000"));
}

#[test]
fn migration_upgrades_a_v1_database_in_place() {
    use reev_data::rust_migrations::Migrator;
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("fts.sqlite");
    drop(FtsIndex::open(&p).unwrap());
    let c = Connection::open(&p).unwrap();
    assert_eq!(Migrator::current(&c).unwrap(), 3);
    // pretend we are a v1 file: drop v2/v3 artifacts and their ledger rows
    c.execute_batch("alter table messages drop column sum; drop table sync_state; delete from _reev_migrations where version in (2,3);").unwrap();
    drop(c);
    let ix = FtsIndex::open(&p).unwrap();
    assert!(dir.path().join("fts-backups/pre-v1-to-v3.sqlite").exists());
    ix.integrity_check().unwrap();
}
