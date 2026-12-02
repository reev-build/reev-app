//! Project-storage data migration (0005 seed, 0006/0007 corrections, reconcileLegacy) on the real Node "before" image.
use reev_data::db;
use reev_data::project_migration::*;
use rusqlite::{params, Connection};
use serde_json::json;
use std::rc::Rc;

fn before() -> (tempfile::TempDir, Connection) {
    let d = tempfile::tempdir().unwrap();
    let src = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/node/project-storage/before.sqlite");
    let dst = d.path().join("w.sqlite");
    std::fs::copy(src, &dst).unwrap();
    (d, db::open(&dst, 25).unwrap())
}
fn legacy_task(c: &Connection, wk: &str, wp: &str, id: &str, title_overridden: i64, deleted: i64) {
    c.execute(
        "INSERT INTO tasks(workspace_key,workspace_path,task_id,title,provider,mode,created_at,updated_at,title_overridden,deleted,task_status) VALUES(?,?,?,'T','zcode','default',10,20,?,?,'completed')",
        params![wk, wp, id, title_overridden, deleted],
    )
    .unwrap();
}
fn run(c: &mut Connection, d: &std::path::Path, ctx: ProjectMigrationContext) -> Rc<ProjectMigrationContext> {
    let ctx = Rc::new(ctx);
    db::migrate_tasks_index_with(c, &d.join("bk"), false, ctx.clone()).unwrap();
    ctx
}
fn q<T: rusqlite::types::FromSql>(c: &Connection, sql: &str) -> T {
    c.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn seeds_projects_from_last_workspace_session_and_assigns_tasks() {
    let (d, mut c) = before();
    legacy_task(&c, "/w/a", "/w/a", "n1", 0, 0);
    legacy_task(&c, "/w/b", "/w/b", "n2", 1, 1);
    legacy_task(&c, "/w/orphan", "/w/orphan", "n3", 0, 0);
    let ctx = ProjectMigrationContext {
        last_workspace_session: vec![
            json!({"kind":"local","workspacePath":"/w/a"}),
            json!({"kind":"local","workspacePath":"/w/b"}),
            json!({"kind":"local","workspacePath":"/x/a"}),
            json!({"kind":"local","workspacePath":"/c/conv","workspacePurpose":"conversation"}),
        ],
        ..Default::default()
    };
    run(&mut c, d.path(), ctx);
    // names dedup: /w/a and /x/a both "a"
    let names: Vec<String> = c.prepare("SELECT name FROM projects ORDER BY position").unwrap().query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
    assert_eq!(names, ["a", "b", "a (2)"]);
    let p: String = q(&c, "SELECT project_id FROM tasks WHERE task_id='n1'");
    assert_eq!(q::<String>(&c, &format!("SELECT root_path FROM project_roots WHERE project_id='{p}'")), "/w/a");
    assert_eq!(q::<Option<String>>(&c, "SELECT project_id FROM tasks WHERE task_id='n3'"), None);
    // identity handoff: ownership decided (8), delete (1) + custom title (2) for t2
    assert_eq!(q::<i64>(&c, "SELECT handoff_pending FROM tasks WHERE task_id='n1'") & 8, 8);
    assert_eq!(q::<i64>(&c, "SELECT handoff_pending FROM tasks WHERE task_id='n2'") & 3, 3);
    assert_eq!(q::<String>(&c, "SELECT host_id FROM tasks WHERE task_id='n1'"), "local");
    assert_eq!(q::<String>(&c, "SELECT cli_last_outcome FROM tasks WHERE task_id='n1'"), "completed");
    // unique host/task index
    assert!(q::<String>(&c, "SELECT sql FROM sqlite_master WHERE name='idx_tasks_host_task'").contains("UNIQUE"));
}

#[test]
fn initial_order_follows_session_order_with_remote_entries() {
    let (d, mut c) = before();
    let remote = json!({"kind":"remote","workspacePath":"/srv/app","target":{"kind":"ssh","host":"Box.Example","username":"me"}});
    let ctx = ProjectMigrationContext {
        last_workspace_session: vec![json!({"kind":"local","workspacePath":"/w/a"}), remote.clone(), json!({"kind":"local","workspacePath":"/w/b"}), json!({"kind":"local","workspacePath":"/w/a"})],
        ..Default::default()
    };
    run(&mut c, d.path(), ctx);
    assert_eq!(q::<i64>(&c, "SELECT position FROM projects WHERE name='a'"), 0);
    assert_eq!(q::<i64>(&c, "SELECT position FROM projects WHERE name='b'"), 2);
    assert_eq!(q::<i64>(&c, "SELECT initial_position FROM remote_project_entries"), 1);
    assert_eq!(q::<String>(&c, "SELECT cached_name FROM remote_project_entries"), "app");
    assert_eq!(q::<String>(&c, "SELECT host_id FROM hosts WHERE kind='ssh'"), q::<String>(&c, "SELECT host_id FROM remote_project_entries"));
    assert!(q::<String>(&c, "SELECT host_id FROM hosts WHERE kind='ssh'").starts_with("remote:ssh:box.example:22:me"));
}

#[test]
fn default_workspace_project_is_soft_deleted_and_tasks_detached() {
    let (d, mut c) = before();
    legacy_task(&c, "/h/.zcode/workspace/default", "/h/.zcode/workspace/default", "n1", 0, 0);
    let ctx = ProjectMigrationContext { last_workspace_session: vec![json!({"kind":"local","workspacePath":"/h/.zcode/workspace/default"})], now: Some(Box::new(|| 5)), ..Default::default() };
    run(&mut c, d.path(), ctx);
    assert_eq!(q::<i64>(&c, "SELECT deleted FROM projects"), 1);
    assert_eq!(q::<Option<String>>(&c, "SELECT project_id FROM tasks WHERE task_id='n1'"), None);
}

#[test]
fn edited_default_workspace_project_is_kept() {
    let (d, mut c) = before();
    let ctx = ProjectMigrationContext { last_workspace_session: vec![json!({"kind":"local","workspacePath":"/h/.zcode/workspace/default"})], now: Some(Box::new(|| 5)), ..Default::default() };
    // pre-seed 0005 only is not possible via public API; instead prove the correction ignores renamed projects.
    run(&mut c, d.path(), ctx);
    // After migration, rename and re-run correction: nothing to do (idempotent, no panic).
    c.execute("UPDATE projects SET deleted=0,name_overridden=1", []).unwrap();
    with_context(Rc::new(ProjectMigrationContext::default()), || migrate_default_workspace_tasks(&c)).unwrap();
    assert_eq!(q::<i64>(&c, "SELECT deleted FROM projects"), 0);
}

#[test]
fn duplicate_task_ids_fall_back_to_non_unique_index_and_warn() {
    let (d, mut c) = before();
    legacy_task(&c, "/w/a", "/w/a", "same", 0, 0);
    legacy_task(&c, "/w/b", "/w/b", "same", 0, 0);
    let ctx = run(&mut c, d.path(), ProjectMigrationContext::default());
    let sql: String = q(&c, "SELECT sql FROM sqlite_master WHERE name='idx_tasks_host_task'");
    assert!(!sql.contains("UNIQUE"), "{sql}");
    assert_eq!(ctx.warnings.borrow().len(), 1);
}

#[test]
fn remote_owner_migrates_task_directories_and_skips_conversations() {
    let (d, mut c) = before();
    let owner = "remote:server:srv";
    legacy_task(&c, "/srv/p1", "/srv/p1", "n1", 0, 0);
    legacy_task(&c, "/srv/.zcode/workspace/x", "/srv/.zcode/workspace/x", "n2", 0, 0);
    legacy_task(&c, "/srv/conv", "/srv/conv", "n3", 0, 0);
    let ctx = ProjectMigrationContext {
        host_id: Some(owner.into()),
        last_workspace_session: vec![json!({"kind":"local","workspacePath":"/srv/conv","workspacePurpose":"conversation"}), json!({"kind":"remote","workspacePath":"/ignored","target":{"kind":"docker","container":"c"}})],
        ..Default::default()
    };
    run(&mut c, d.path(), ctx);
    assert_eq!(q::<i64>(&c, &format!("SELECT count(*) FROM projects WHERE host_id<>'{owner}'")), 0);
    let roots: Vec<String> = c.prepare("SELECT root_path FROM project_roots WHERE root_path LIKE '/srv/%'").unwrap().query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
    assert_eq!(roots, ["/srv/p1"]);
    assert_eq!(q::<i64>(&c, "SELECT count(*) FROM remote_project_entries"), 0);
    assert_eq!(q::<String>(&c, "SELECT host_id FROM tasks WHERE task_id='n1'"), owner);
}

#[test]
fn reconcile_legacy_is_idempotent_and_marks_handoff_bits() {
    let (d, mut c) = before();
    run(&mut c, d.path(), ProjectMigrationContext::default());
    // a task written by an old version after the migration: no identity yet, deleted + custom title
    legacy_task(&c, "/n/a", "/n/a", "late", 1, 1);
    reconcile_legacy(&c, None).unwrap();
    let h: i64 = q(&c, "SELECT handoff_pending FROM tasks WHERE task_id='late'");
    assert_eq!(h & 11, 11);
    reconcile_legacy(&c, None).unwrap();
    assert_eq!(q::<i64>(&c, "SELECT handoff_pending FROM tasks WHERE task_id='late'"), h);
}

#[test]
fn admit_task_identity_assigns_unique_root_project() {
    let (d, mut c) = before();
    run(&mut c, d.path(), ProjectMigrationContext { last_workspace_session: vec![json!({"kind":"local","workspacePath":"/w/a"})], ..Default::default() });
    legacy_task(&c, "/w/a", "/w/a", "new", 0, 0);
    admit_task_identity(&c, "/w/a", None, "new", None).unwrap();
    assert!(q::<Option<String>>(&c, "SELECT project_id FROM tasks WHERE task_id='new'").is_some());
    assert_eq!(q::<String>(&c, "SELECT root_path FROM tasks WHERE task_id='new'"), "/w/a");
}

#[test]
fn identity_builders_match_ts_normalization() {
    assert_eq!(build_server_remote_workspace_identity(" My Server!! ", "\\a\\\\b/").unwrap(), "remote:server:my-server:/a/b");
    assert!(build_server_remote_workspace_identity("!!!", "/").is_none());
    assert_eq!(build_remote_workspace_identity("/p", &json!({"kind":"server","url":"https://Host.example:443/x"})).unwrap(), "remote:server:host.example:/p");
    assert_eq!(build_remote_workspace_identity("/p", &json!({"kind":"wsl"})).unwrap(), "remote:wsl:default:/p");
    assert_eq!(build_remote_workspace_identity("/p", &json!({"kind":"ssh","host":"H","username":"u","port":2200})).unwrap(), "remote:ssh:h:2200:u:/p");
}
