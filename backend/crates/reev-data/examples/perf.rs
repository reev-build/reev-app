use reev_data::{clistore, db, tasklist::*};
use rusqlite::params;
use std::time::Instant;
fn main() {
    let d = std::env::temp_dir().join("perf-data");
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let t = Instant::now();
    let mut ti = db::open(&d.join("tasks.sqlite"), 25).unwrap();
    db::migrate_tasks_index(&mut ti, &d.join("bk"), false).unwrap();
    println!("fresh tasks-index migrate: {:?}", t.elapsed());
    let t = Instant::now();
    db::migrate_tasks_index(&mut ti, &d.join("bk"), false).unwrap();
    println!("warm reopen migrate (no-op): {:?}", t.elapsed());
    let mut cs = db::open(&d.join("cli.sqlite"), 25).unwrap();
    let t = Instant::now();
    db::migrate_cli_store(&mut cs, &d.join("bk")).unwrap();
    println!("fresh cli-store migrate: {:?}", t.elapsed());
    let t = Instant::now();
    db::migrate_cli_store(&mut cs, &d.join("bk")).unwrap();
    println!("warm cli-store migrate (no-op): {:?}", t.elapsed());

    ti.execute("INSERT OR IGNORE INTO hosts(host_id,kind,position) VALUES('local','local',0)", []).unwrap();
    let tx = ti.transaction().unwrap();
    for i in 0..37_000i64 {
        let ws = format!("/w/{}", i % 40);
        tx.execute("INSERT INTO tasks(workspace_key,workspace_path,task_id,title,provider,mode,created_at,updated_at,host_id,root_path,cli_title,cli_created_at,cli_updated_at,cli_last_outcome,pinned,archived) VALUES(?,?,?,?,'zcode','default',?,?,'local',?,?,?,?,'completed',?,?)", params![ws, ws, format!("t{i}"), "t", i, i, ws, format!("Task number {i} about sessions"), i, i * 2, (i % 50 == 0) as i64, (i % 7 == 0) as i64]).unwrap();
    }
    tx.commit().unwrap();
    let scopes = |n: usize| (0..n).map(|k| WorkspaceScope { workspace_path: format!("/w/{k}"), workspace_identity: None, workspace_purpose: None }).collect::<Vec<_>>();
    for (name, kind) in [("active", ListKind::Active), ("timeline", ListKind::Timeline), ("pinned", ListKind::Pinned), ("archived", ListKind::Archived)] {
        let q = TaskListQuery { kind, workspace_scopes: scopes(40), sort_by: SortBy::Updated, search: None, limit: Some(50.0), provider: Some("zcode".into()) };
        let t = Instant::now();
        let r = query_task_list(&ti, &q).unwrap();
        println!("task list {name} (37k rows, 40 ws, limit 50): {:?} total={}", t.elapsed(), r.total);
    }
    let q = TaskListQuery { kind: ListKind::Active, workspace_scopes: scopes(40), sort_by: SortBy::Updated, search: Some("number 123".into()), limit: Some(50.0), provider: Some("zcode".into()) };
    let t = Instant::now();
    let r = query_task_list(&ti, &q).unwrap();
    println!("task list search 'number 123': {:?} total={}", t.elapsed(), r.total);

    let tx = cs.transaction().unwrap();
    for i in 0..50_000i64 {
        tx.execute("INSERT INTO session(id,project_id,slug,directory,title,version,time_created,time_updated,task_type) VALUES(?,'p',?,?,?,'0.1',1,?,'interactive')", params![format!("s{i}"), format!("s{i}"), format!("/w/{}", i % 40), "t", i]).unwrap();
    }
    tx.commit().unwrap();
    let t = Instant::now();
    let v = clistore::stored_session_summaries(&cs, "/w/3").unwrap();
    println!("stored_session_summaries (50k sessions, 1250 in dir, limit 200): {:?} n={}", t.elapsed(), v.len());
    let t = Instant::now();
    let v = clistore::list_sessions(&cs, &clistore::ListSessionsInput { limit: Some(50), roots: true, ..Default::default() }).unwrap();
    println!("list_sessions newest 50 roots: {:?} n={}", t.elapsed(), v.len());
    {
        let (name, sql) = ("task list active", "SELECT task_id FROM tasks WHERE workspace_key IN ('/w/1','/w/2') AND deleted=0 AND coalesce(cli_deleted,0)=0 AND archived=0 AND cli_created_at IS NOT NULL ORDER BY cli_updated_at DESC LIMIT 50");
        let p: Vec<String> = ti.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap().query_map([], |r| r.get::<_, String>(3)).unwrap().map(|r| r.unwrap()).collect();
        println!("plan {name}: {p:?}");
    }
    let p: Vec<String> = cs.prepare("EXPLAIN QUERY PLAN select * from session where time_deleted is null and directory = '/w/3' and task_type in ('interactive','fork') order by time_updated desc, id desc limit 200").unwrap().query_map([], |r| r.get::<_, String>(3)).unwrap().map(|r| r.unwrap()).collect();
    println!("plan sessions by dir: {p:?}");
}
