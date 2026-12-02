use reev_data::db;
use reev_data::projects::*;
use rusqlite::{params, Connection};

fn fixture() -> (tempfile::TempDir, Connection) {
    let d = tempfile::tempdir().unwrap();
    let mut c = db::open(&d.path().join("t.sqlite"), 25).unwrap();
    db::migrate_tasks_index(&mut c, &d.path().join("bk"), false).unwrap();
    c.execute("INSERT OR IGNORE INTO hosts(host_id,kind,position) VALUES('local','local',0)", []).unwrap();
    (d, c)
}
fn add(c: &Connection, id: &str, path: &str, ident: Option<&str>) {
    let key = ident.unwrap_or(path);
    let host = reev_data::identity::remote_host_id_from_workspace_identity(key).unwrap_or("local".into());
    c.execute("INSERT OR IGNORE INTO hosts(host_id,kind,position) VALUES(?,?,0)", params![host, if host == "local" { "local" } else { "server" }]).unwrap();
    c.execute(
        "INSERT INTO tasks(workspace_key,workspace_path,workspace_identity,task_id,title,provider,mode,created_at,updated_at,host_id,root_path,cli_created_at,cli_updated_at,cli_last_outcome) VALUES(?,?,?,?,'t','zcode','default',1,2,?,?,1,2,'completed')",
        params![key, path, ident, id, host, path],
    )
    .unwrap();
}
fn roots(p: &VirtualProject) -> Vec<&str> {
    p.roots.iter().map(|r| r.root_path.as_str()).collect()
}
fn s(x: &str) -> String {
    x.to_string()
}
fn save(roots: &[&str]) -> SaveProjectInput {
    SaveProjectInput { roots: Some(roots.iter().map(|r| s(r)).collect()), ..Default::default() }
}
fn err(r: Result<impl std::fmt::Debug, reev_data::error::DataError>) -> String {
    r.unwrap_err().to_string()
}

#[test]
fn foreign_host_directory_read_rejected() {
    let (_d, c) = fixture();
    c.execute("INSERT INTO hosts(host_id,kind) VALUES ('remote:server:s','server')", []).unwrap();
    let foreign = ProjectRepository::new(&c, Some("remote:server:s"));
    let p = foreign.save_project(&save(&["/remote"])).unwrap();
    let task = ProjectTaskRef { workspace_path: "/remote".into(), task_id: "remote-task".into(), workspace_identity: Some("remote:server:s:/remote".into()) };
    foreign.reserve_created_task(&task, Some(&p.id), None).unwrap();
    assert!(err(ProjectRepository::new(&c, None).resolve_session_directories(&task)).contains("project.host-mismatch"));
    assert!(foreign.resolve_session_directories(&task).unwrap().additional_directories.is_empty());
}

#[test]
fn frozen_scheduled_execution_after_roots_change() {
    let (_d, c) = fixture();
    let repo = ProjectRepository::new(&c, None);
    let p = repo.save_project(&save(&["/old", "/extra"])).unwrap();
    repo.save_project(&SaveProjectInput { id: Some(p.id.clone()), roots: Some(vec![s("/new")]), ..Default::default() }).unwrap();
    repo.delete_project(&p.id).unwrap();
    let task = ProjectTaskRef::new("/old", "scheduled");
    let dirs = repo.reserve_created_task(&task, Some(&p.id), Some(&[s("/extra")])).unwrap();
    assert_eq!(dirs, ProjectDirectories { workspace_path: s("/old"), project_id: Some(p.id.clone()), additional_directories: vec![s("/extra")] });
    assert!(err(repo.reserve_created_task(&ProjectTaskRef::new("/old", "ordinary"), Some(&p.id), None)).contains("project.deleted"));
    c.execute("INSERT INTO hosts(host_id,kind) VALUES ('remote:server:other','server')", []).unwrap();
    let foreign = ProjectRepository::new(&c, Some("remote:server:other")).save_project(&save(&["/old"])).unwrap();
    assert!(err(repo.reserve_created_task(&ProjectTaskRef::new("/old", "cross"), Some(&foreign.id), Some(&[]))).contains("project.cross-host-move"));
    // idempotent: existing row keeps frozen dirs
    let again = repo.reserve_created_task(&task, None, Some(&[])).unwrap();
    assert_eq!(again.additional_directories, vec![s("/extra")]);
}

#[test]
fn cold_tree_ignores_stale_json_status_and_identity() {
    let (_d, c) = fixture();
    add(&c, "cold", "/repo", None);
    c.execute("UPDATE tasks SET cli_last_outcome=NULL, meta_json='{\"status\":\"running\",\"workspaceIdentity\":\"remote:stale\"}'", []).unwrap();
    let t = ProjectRepository::new(&c, None).read_tree(&TreeOptions::default()).unwrap();
    assert!(t.tasks[0].get("status").is_none());
    assert!(t.tasks[0].get("workspaceIdentity").is_none());
    assert_eq!(t.tasks[0]["mode"], "default");
    assert_eq!(t.tasks[0]["title"], "");
}

#[test]
fn source_server_identity_across_route_aliases() {
    let (_d, c) = fixture();
    let host = "remote:server:stable-source";
    add(&c, "a", "/repo", Some("remote:server:stable-source:/repo"));
    let repo = ProjectRepository::new(&c, Some(host));
    assert_eq!(repo.read_tree(&TreeOptions::default()).unwrap().tasks.len(), 1);
    let p = repo.save_project(&save(&["/repo"])).unwrap();
    assert_eq!(p.host_id, host);
    let t = ProjectTaskRef { workspace_path: "/repo".into(), task_id: "a".into(), workspace_identity: Some("remote:server:stable-source:/repo".into()) };
    repo.move_task(&t, &p.id, false).unwrap();
    let n = ProjectTaskRef { workspace_path: "/repo".into(), task_id: "new".into(), workspace_identity: Some("remote:server:stable-source:/repo".into()) };
    assert!(repo.reserve_created_task(&n, Some(&p.id), None).unwrap().additional_directories.is_empty());
    // remote: two roots rejected, root immutable, project required
    assert!(err(repo.save_project(&save(&["/a", "/b"]))).contains("project.remote-single-root-required"));
    assert!(err(repo.save_project(&SaveProjectInput { id: Some(p.id.clone()), roots: Some(vec![s("/other")]), ..Default::default() })).contains("project.remote-root-immutable"));
    assert!(err(repo.reserve_created_task(&ProjectTaskRef::new("/repo", "x"), None, None)).contains("project.remote-project-required"));
}

#[test]
fn pin_keeps_roots_and_name_ownership() {
    let (_d, c) = fixture();
    let repo = ProjectRepository::new(&c, None);
    let created = repo.save_project(&save(&["/a"])).unwrap();
    repo.save_project(&SaveProjectInput { id: Some(created.id.clone()), roots: Some(vec![s("/a"), s("/b")]), ..Default::default() }).unwrap();
    let pinned = repo.save_project(&SaveProjectInput { id: Some(created.id), pinned: Some(true), ..Default::default() }).unwrap();
    assert_eq!(roots(&pinned), ["/a", "/b"]);
    assert!(!pinned.name_overridden && pinned.pinned);
    assert_eq!(pinned.name, "a");
}

#[test]
fn name_dedup_and_position_prepend() {
    let (_d, c) = fixture();
    let repo = ProjectRepository::new(&c, None);
    let a = repo.save_project(&save(&["/x/app"])).unwrap();
    let b = repo.save_project(&save(&["/y/app/"])).unwrap();
    assert_eq!((a.name.as_str(), b.name.as_str()), ("app", "app (2)"));
    assert!(b.position < a.position);
    let ids = repo.read_tree(&TreeOptions { include_tasks: Some(false), ..Default::default() }).unwrap().projects.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids, [b.id.clone(), a.id.clone()]);
    repo.reorder_projects(&[a.id.clone(), b.id.clone()]).unwrap();
    let ids = repo.read_tree(&TreeOptions::default()).unwrap().projects.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids, [a.id.clone(), b.id.clone()]);
    assert!(err(repo.reorder_projects(&[a.id.clone(), a.id.clone()])).contains("project.duplicate-order"));
    let named = repo.save_project(&SaveProjectInput { name: Some("  Custom ".into()), roots: Some(vec![s("/z")]), ..Default::default() }).unwrap();
    assert!(named.name_overridden && named.name == "Custom");
}

#[test]
fn archive_inactive_by_cli_time_only() {
    let (_d, c) = fixture();
    for id in ["stale", "pinned", "unread", "running", "recent", "failed", "unknown", "nofacts"] {
        add(&c, id, &format!("/outside/{id}"), None);
    }
    c.execute_batch("UPDATE tasks SET project_id=NULL,cli_updated_at=10,cli_last_outcome='completed';
      UPDATE tasks SET pinned=1 WHERE task_id='pinned'; UPDATE tasks SET unread_at=20 WHERE task_id='unread';
      UPDATE tasks SET cli_updated_at=200 WHERE task_id='recent'; UPDATE tasks SET cli_last_outcome='error' WHERE task_id='failed';
      UPDATE tasks SET cli_last_outcome=NULL WHERE task_id='unknown'; UPDATE tasks SET cli_updated_at=NULL,cli_last_outcome=NULL WHERE task_id='nofacts'").unwrap();
    let repo = ProjectRepository::new(&c, None).with_clock(|| 777);
    let input = AutoArchiveInput { cutoff: 100, active_tasks: vec![ProjectTaskRef::new("/outside/running", "running")], delete_cutoff: None };
    let mut got: Vec<String> = repo.archive_inactive(&input).unwrap().into_iter().map(|t| t.task_id).collect();
    got.sort();
    assert_eq!(got, ["failed", "stale", "unknown", "unread"]);
    let at: i64 = c.query_row("SELECT archived_at FROM tasks WHERE task_id='stale'", [], |r| r.get(0)).unwrap();
    assert_eq!(at, 777);
    let unread: i64 = c.query_row("SELECT unread_at FROM tasks WHERE task_id='unread'", [], |r| r.get(0)).unwrap();
    assert_eq!(unread, 20);
    assert!(repo.archive_inactive(&input).unwrap().is_empty());
}

#[test]
fn delete_expired_archived_guards() {
    let (_d, c) = fixture();
    for id in ["expired", "recent", "pinned", "active", "nofacts", "noTimestamps", "bothNull", "plain"] {
        add(&c, id, &format!("/outside/{id}"), None);
    }
    let now = 1_000_000_000_000i64;
    let day = 86_400_000i64;
    c.execute_batch(&format!("UPDATE tasks SET cli_created_at={a},cli_updated_at={a},cli_last_outcome='completed';
      UPDATE tasks SET archived=1,archived_at={b} WHERE task_id='expired';
      UPDATE tasks SET archived=1,archived_at={r} WHERE task_id='recent';
      UPDATE tasks SET archived=1,archived_at={b},pinned=1 WHERE task_id='pinned';
      UPDATE tasks SET archived=1,archived_at={b} WHERE task_id='active';
      UPDATE tasks SET archived=1,archived_at={b},cli_created_at=NULL WHERE task_id='nofacts';
      UPDATE tasks SET archived=1,archived_at=NULL WHERE task_id='noTimestamps';
      UPDATE tasks SET archived=1,archived_at=NULL,cli_updated_at=NULL WHERE task_id='bothNull';
      UPDATE tasks SET archived=0,archived_at=NULL WHERE task_id='plain'", a = now - 90 * day, b = now - 30 * day, r = now - 2 * day)).unwrap();
    let repo = ProjectRepository::new(&c, None);
    let mut input = AutoArchiveInput { cutoff: now, active_tasks: vec![ProjectTaskRef::new("/outside/active", "active")], delete_cutoff: None };
    assert!(repo.delete_expired_archived(&input).unwrap().is_empty());
    let n: i64 = c.query_row("SELECT count(1) FROM tasks WHERE deleted=1", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0);
    input.delete_cutoff = Some(now - 7 * day);
    let mut got: Vec<String> = repo.delete_expired_archived(&input).unwrap().into_iter().map(|t| t.task_id).collect();
    got.sort();
    assert_eq!(got, ["expired", "noTimestamps"]);
    let bit: i64 = c.query_row("SELECT handoff_pending & 1 FROM tasks WHERE task_id='expired'", [], |r| r.get(0)).unwrap();
    assert_eq!(bit, 1);
    let mut left: Vec<String> = repo.read_tree(&TreeOptions::default()).unwrap().tasks.iter().map(|t| t["taskId"].as_str().unwrap().to_string()).collect();
    left.sort();
    assert_eq!(left, ["active", "bothNull", "pinned", "plain", "recent"]);
    let dt = repo.read_tree(&TreeOptions { include_deleted_tasks: true, ..Default::default() }).unwrap().deleted_tasks.unwrap();
    assert_eq!(dt.len(), 2);
}

#[test]
fn reserve_before_facts_and_retry_never_overwrites_move() {
    let (_d, c) = fixture();
    let repo = ProjectRepository::new(&c, None);
    let a = repo.save_project(&save(&["/a", "/b"])).unwrap();
    let b = repo.save_project(&save(&["/a", "/c"])).unwrap();
    let task = ProjectTaskRef::new("/a", "reserved");
    let d = repo.reserve_created_task(&task, Some(&a.id), None).unwrap();
    assert_eq!((d.project_id.as_deref(), d.additional_directories.clone()), (Some(a.id.as_str()), vec![s("/b")]));
    assert!(repo.read_tree(&TreeOptions::default()).unwrap().tasks.is_empty());
    repo.move_task(&task, &b.id, false).unwrap();
    assert_eq!(repo.reserve_created_task(&task, Some(&a.id), None).unwrap().additional_directories, vec![s("/c")]);
    let g = ProjectTaskRef::new("/a", "global");
    repo.reserve_created_task(&g, None, None).unwrap();
    assert_eq!(repo.resolve_session_directories(&g).unwrap(), ProjectDirectories { workspace_path: s("/a"), project_id: None, additional_directories: vec![] });
    let (cc, ca, hp, meta): (Option<i64>, i64, i64, String) = c.query_row("SELECT cli_created_at,created_at,handoff_pending,meta_json FROM tasks WHERE task_id='global'", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).unwrap();
    assert_eq!((cc, ca, hp), (None, 0, 8));
    let m: serde_json::Value = serde_json::from_str(&meta).unwrap();
    assert_eq!(m["traceId"], "zcode-global");
    assert_eq!(m["mode"], "default");
    assert!(err(repo.reserve_created_task(&ProjectTaskRef::new("/foreign", "bad"), Some(&a.id), None)).contains("project.cwd-not-in-roots"));
    let n: i64 = c.query_row("SELECT count(*) FROM tasks WHERE task_id='bad'", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0);
}

#[test]
fn initialize_root_once() {
    let (_d, c) = fixture();
    let repo = ProjectRepository::new(&c, None);
    let p = repo.save_project(&save(&[])).unwrap();
    assert_eq!(repo.initialize_project_root(&p.id, "/generated").unwrap().roots, vec![ProjectRoot { root_path: s("/generated"), position: 0, is_primary: true }]);
    repo.save_project(&SaveProjectInput { id: Some(p.id.clone()), roots: Some(vec![s("/chosen")]), ..Default::default() }).unwrap();
    assert_eq!(roots(&repo.initialize_project_root(&p.id, "/late").unwrap()), ["/chosen"]);
    repo.delete_project(&p.id).unwrap();
    assert!(err(repo.initialize_project_root(&p.id, "/late")).contains("project.deleted"));
}

#[test]
fn move_requires_root_ack_and_rejects_cross_host() {
    let (_d, c) = fixture();
    add(&c, "s", "/a", None);
    let repo = ProjectRepository::new(&c, None);
    let target = repo.save_project(&SaveProjectInput { name: Some("Target".into()), roots: Some(vec![s("/b")]), ..Default::default() }).unwrap();
    let task = ProjectTaskRef::new("/a", "s");
    assert!(err(repo.move_task(&task, &target.id, false)).contains("project.root-confirmation-required"));
    repo.move_task(&task, &target.id, true).unwrap();
    let d = repo.resolve_session_directories(&task).unwrap();
    assert_eq!((d.project_id.as_deref(), d.additional_directories), (Some(target.id.as_str()), vec![s("/b")]));
    let (wp, up): (String, i64) = c.query_row("SELECT workspace_path,cli_updated_at FROM tasks", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!((wp.as_str(), up), ("/a", 2));
    c.execute("INSERT INTO hosts(host_id,kind) VALUES ('remote:ssh:x:22:u','ssh')", []).unwrap();
    assert!(err(repo.save_project(&SaveProjectInput { host_id: Some(s("remote:ssh:x:22:u")), roots: Some(vec![s("/a")]), ..Default::default() })).contains("project.host-immutable"));
    let remote = ProjectRepository::new(&c, Some("remote:ssh:x:22:u")).save_project(&save(&["/a"])).unwrap();
    assert!(err(repo.move_task(&task, &remote.id, true)).contains("project.cross-host-move"));
    assert!(err(repo.move_task(&ProjectTaskRef::new("/a", "nope"), &target.id, true)).contains("project.task-not-found"));
}

#[test]
fn delete_keeps_roots_and_restore_needs_matching() {
    let (_d, c) = fixture();
    add(&c, "s", "/a", None);
    let repo = ProjectRepository::new(&c, None);
    let p = repo.save_project(&save(&["/a"])).unwrap();
    repo.move_task(&ProjectTaskRef::new("/a", "s"), &p.id, false).unwrap();
    repo.save_project(&SaveProjectInput { id: Some(p.id.clone()), roots: Some(vec![s("/a"), s("/b")]), primary_root: Some(s("/b")), ..Default::default() }).unwrap();
    repo.delete_project(&p.id).unwrap();
    repo.delete_project(&p.id).unwrap();
    let tree = repo.read_tree(&TreeOptions::default()).unwrap();
    assert!(tree.projects.is_empty());
    assert_eq!(tree.tasks[0]["projectId"], p.id.as_str());
    assert_eq!(repo.resolve_session_directories(&ProjectTaskRef::new("/a", "s")).unwrap().additional_directories, vec![s("/b")]);
    assert!(err(repo.save_project(&SaveProjectInput { restore_project_id: Some(p.id.clone()), roots: Some(vec![s("/a")]), ..Default::default() })).contains("project.restore-roots-mismatch"));
    let r = repo.save_project(&SaveProjectInput { restore_project_id: Some(p.id.clone()), roots: Some(vec![s("/b"), s("/a")]), name: Some("Restored".into()), primary_root: Some(s("/a")), ..Default::default() }).unwrap();
    assert_eq!((r.id.as_str(), r.name.as_str(), r.deleted), (p.id.as_str(), "Restored", false));
    assert_eq!(r.roots.iter().find(|x| x.is_primary).unwrap().root_path, "/a");
    assert!(err(repo.save_project(&SaveProjectInput { id: Some(s("missing")), ..Default::default() })).contains("project.not-found"));
}

#[test]
fn overlapping_projects_exact_ownership_and_broken_refs() {
    let (_d, c) = fixture();
    add(&c, "s", "/a", None);
    let repo = ProjectRepository::new(&c, None);
    let first = repo.save_project(&save(&["/a"])).unwrap();
    repo.move_task(&ProjectTaskRef::new("/a", "s"), &first.id, false).unwrap();
    repo.save_project(&SaveProjectInput { id: Some(first.id.clone()), roots: Some(vec![s("/a"), s("/b")]), ..Default::default() }).unwrap();
    repo.save_project(&save(&["/a", "/c"])).unwrap();
    let t = ProjectTaskRef::new("/a", "s");
    assert_eq!(repo.resolve_session_directories(&t).unwrap().additional_directories, vec![s("/b")]);
    assert_eq!(repo.resolve_session_directories(&ProjectTaskRef::new("/a", "TUI-new")).unwrap(), ProjectDirectories { workspace_path: s("/a"), project_id: None, additional_directories: vec![] });
    c.execute("UPDATE tasks SET project_id=NULL", []).unwrap();
    assert!(repo.resolve_session_directories(&t).unwrap().additional_directories.is_empty());
    c.execute("UPDATE tasks SET project_id='missing'", []).unwrap();
    assert!(err(repo.resolve_session_directories(&t)).contains("project.not-found"));
}
