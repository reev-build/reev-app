use reev_services::project::*;
use reev_services::ServiceError;
use rusqlite::Connection;
use serde_json::{json, Value};

const TASKS_V1: &str = "CREATE TABLE tasks (workspace_key TEXT NOT NULL, workspace_path TEXT NOT NULL, workspace_identity TEXT, task_id TEXT NOT NULL,
 title TEXT NOT NULL DEFAULT '', task_status TEXT, provider TEXT, mode TEXT NOT NULL DEFAULT 'build', model TEXT, migration_source TEXT, forked_from_task_id TEXT,
 created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, unread_at INTEGER, last_unread_at INTEGER NOT NULL DEFAULT 0, pinned INTEGER NOT NULL DEFAULT 0,
 archived INTEGER NOT NULL DEFAULT 0, deleted INTEGER NOT NULL DEFAULT 0, title_overridden INTEGER NOT NULL DEFAULT 0, meta_json TEXT NOT NULL DEFAULT '{}', PRIMARY KEY (workspace_key, task_id));";

fn svc(d: &tempfile::TempDir, owner: Option<&str>) -> ProjectService {
    let c = Connection::open(d.path().join("t.sqlite")).unwrap();
    c.execute_batch(TASKS_V1).unwrap();
    ProjectService::from_connection(c, d.path().join("ws"), owner.map(String::from)).unwrap()
}
fn code(e: ServiceError) -> String { e.to_string() }
fn dir(d: &tempfile::TempDir, n: &str) -> String { let p = d.path().join(n); std::fs::create_dir_all(&p).unwrap(); p.to_string_lossy().to_string() }

#[test]
fn save_read_name_dedupe_primary_and_validation() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d, None);
    let a = dir(&d, "a/app");
    let b = dir(&d, "b/app");
    let p1 = s.save_project(&json!({"roots": [a]})).unwrap();
    assert_eq!(p1["name"], "app");
    assert_eq!(p1["roots"][0]["isPrimary"], true);
    let p2 = s.save_project(&json!({"roots": [b, a.clone()], "primaryRoot": a})).unwrap();
    assert_eq!(p2["name"], "app (2)");
    assert_eq!(p2["roots"][1]["isPrimary"], true);
    // newest project first
    let list = s.read_projects(&Value::Null).unwrap();
    assert_eq!(list[0]["id"], p2["id"]);
    assert_eq!(list[0]["primaryRootStatus"], "available");
    // validation codes
    assert_eq!(code(s.save_project(&json!({"roots": ["rel/path"]})).unwrap_err()), "project.absolute-path-required");
    assert_eq!(code(s.save_project(&json!({"roots": ["/definitely/missing/dir"]})).unwrap_err()), "project.directory-required");
    assert_eq!(code(s.save_project(&json!({"id": "x", "restoreProjectId": "y"})).unwrap_err()), "project.ambiguous-save");
    assert_eq!(code(s.save_project(&json!({"bogus": 1})).unwrap_err()), "project.invalid-params");
    assert_eq!(code(s.save_project(&json!({"roots": [dir(&d, "z")], "primaryRoot": "/nope"})).unwrap_err()), "project.invalid-primary-root");
    assert_eq!(code(s.save_project(&json!({"id": "missing"})).unwrap_err()), "project.not-found");
    // rename overrides
    let r = s.save_project(&json!({"id": p1["id"], "name": " Mine "})).unwrap();
    assert_eq!(r["name"], "Mine");
    assert_eq!(r["nameOverridden"], true);
}

#[test]
fn delete_restore_reorder() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d, None);
    let a = s.save_project(&json!({"roots": [dir(&d, "a")]})).unwrap();
    let b = s.save_project(&json!({"roots": [dir(&d, "b")]})).unwrap();
    let ids = |v: Value| v.as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    s.reorder_projects(&[a["id"].as_str().unwrap().into(), b["id"].as_str().unwrap().into()], None).unwrap();
    assert_eq!(ids(s.read_projects(&Value::Null).unwrap())[0], a["id"].as_str().unwrap());
    assert_eq!(code(s.reorder_projects(&[a["id"].as_str().unwrap().into(), a["id"].as_str().unwrap().into()], None).unwrap_err()), "project.duplicate-order");
    s.delete_project(a["id"].as_str().unwrap(), None).unwrap();
    s.delete_project(a["id"].as_str().unwrap(), None).unwrap(); // idempotent
    assert_eq!(s.read_projects(&Value::Null).unwrap().as_array().unwrap().len(), 1);
    assert_eq!(s.read_projects(&json!({"includeDeleted": true})).unwrap().as_array().unwrap().len(), 2);
    assert_eq!(code(s.save_project(&json!({"id": a["id"]})).unwrap_err()), "project.deleted");
    assert_eq!(code(s.save_project(&json!({"restoreProjectId": a["id"], "roots": [dir(&d, "other")]})).unwrap_err()), "project.restore-roots-mismatch");
    let r = s.save_project(&json!({"restoreProjectId": a["id"], "roots": [dir(&d, "a")]})).unwrap();
    assert_eq!(r["deleted"], false);
}

#[test]
fn prepare_session_paths() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d, None);
    // global task => unique dir
    let g = s.prepare_session(&json!({})).unwrap();
    assert!(std::path::Path::new(g["workspacePath"].as_str().unwrap()).is_dir());
    assert_eq!(g["projectId"], Value::Null);
    // draft is deterministic and reusable
    let id = "123e4567-e89b-42d3-a456-426614174000";
    let d1 = s.prepare_session(&json!({"draftId": id})).unwrap();
    let d2 = s.prepare_session(&json!({"draftId": id, "reuseDraft": true})).unwrap();
    assert_eq!(d1["workspacePath"], d2["workspacePath"]);
    assert_eq!(code(s.prepare_session(&json!({"reuseDraft": true})).unwrap_err()), "project.invalid-draft-target");
    assert_eq!(code(s.prepare_session(&json!({"draftId": "nope"})).unwrap_err()), "project.invalid-params");
    // project with roots
    let a = dir(&d, "a"); let b = dir(&d, "b");
    let p = s.save_project(&json!({"roots": [a.clone(), b.clone()]})).unwrap();
    let r = s.prepare_session(&json!({"projectId": p["id"]})).unwrap();
    assert_eq!(r["workspacePath"], a);
    assert_eq!(r["additionalDirectories"], json!([b]));
    // empty project gets its own dir
    let e = s.save_project(&json!({"defaultName": "Empty"})).unwrap();
    let r = s.prepare_session(&json!({"projectId": e["id"]})).unwrap();
    assert!(r["workspacePath"].as_str().unwrap().ends_with(e["id"].as_str().unwrap()));
    // missing primary root
    std::fs::remove_dir_all(&a).unwrap();
    assert_eq!(code(s.prepare_session(&json!({"projectId": p["id"]})).unwrap_err()), "project.primaryRootMissing");
    assert_eq!(code(s.prepare_session(&json!({"projectId": "nope"})).unwrap_err()), "project.not-found");
}

#[test]
fn tasks_reserve_resolve_move_tree() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d, None);
    let a = dir(&d, "a"); let b = dir(&d, "b");
    let pa = s.save_project(&json!({"roots": [a.clone()]})).unwrap();
    let pb = s.save_project(&json!({"roots": [b.clone()]})).unwrap();
    let t = json!({"workspacePath": a, "taskId": "t1"});
    let dirs = s.reserve_created_task(&t, pa["id"].as_str(), None).unwrap();
    assert_eq!(dirs["workspacePath"], a);
    assert_eq!(dirs["projectId"], pa["id"]);
    // reserving outside roots without explicit dirs is rejected
    assert_eq!(code(s.reserve_created_task(&json!({"workspacePath": b, "taskId": "t2"}), pa["id"].as_str(), None).unwrap_err()), "project.cwd-not-in-roots");
    // retry does not overwrite
    assert_eq!(s.reserve_created_task(&t, None, None).unwrap()["projectId"], pa["id"]);
    // resolve for unknown task = request echoed, no project
    assert_eq!(s.resolve_session_directories(&json!({"workspacePath": "/x", "taskId": "zz"}), None).unwrap()["projectId"], Value::Null);
    // move needs confirmation for a root not in project
    assert_eq!(code(s.move_task(&json!({"task": t, "projectId": pb["id"]})).unwrap_err()), "project.root-confirmation-required");
    s.move_task(&json!({"task": t, "projectId": pb["id"], "addMissingRoot": true})).unwrap();
    let r = s.resolve_session_directories(&t, None).unwrap();
    assert_eq!(r["projectId"], pb["id"]);
    assert_eq!(code(s.move_task(&json!({"task": {"workspacePath": a, "taskId": "none"}, "projectId": pb["id"]})).unwrap_err()), "project.task-not-found");
    // tree only lists tasks with CLI facts; reserved rows are hidden until then
    assert!(s.read_tree(&Value::Null).unwrap()["tasks"].as_array().unwrap().is_empty());
    let c = Connection::open(d.path().join("t.sqlite")).unwrap();
    c.execute("UPDATE tasks SET provider='glm', cli_title='Hello', cli_created_at=10, cli_updated_at=20, cli_last_outcome='ok' WHERE task_id='t1'", []).unwrap();
    let tree = s.read_tree(&Value::Null).unwrap();
    assert_eq!(tree["tasks"][0]["title"], "Hello");
    assert_eq!(tree["tasks"][0]["status"], "completed");
    assert_eq!(tree["tasks"][0]["projectId"], pb["id"]);
}

#[test]
fn archive_and_auto_delete() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d, None);
    let a = dir(&d, "a");
    let p = s.save_project(&json!({"roots": [a.clone()]})).unwrap();
    for id in ["old", "new", "pin", "act"] {
        s.reserve_created_task(&json!({"workspacePath": a, "taskId": id}), p["id"].as_str(), None).unwrap();
    }
    let c = Connection::open(d.path().join("t.sqlite")).unwrap();
    c.execute("UPDATE tasks SET provider='glm', cli_created_at=1, cli_updated_at=CASE task_id WHEN 'new' THEN 1000 ELSE 10 END, pinned=(task_id='pin')", []).unwrap();
    let r = s.archive_inactive(500, &[(a.clone(), "act".into())]).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0]["taskId"], "old");
    // never = no writes
    assert!(s.delete_expired_archived(None, &[]).unwrap().is_empty());
    let r = s.delete_expired_archived(Some(now() + 10_000), &[]).unwrap();
    assert_eq!(r.len(), 1);
    let deleted: i64 = c.query_row("SELECT deleted FROM tasks WHERE task_id='old'", [], |r| r.get(0)).unwrap();
    assert_eq!(deleted, 1);
    let hp: i64 = c.query_row("SELECT handoff_pending FROM tasks WHERE task_id='old'", [], |r| r.get(0)).unwrap();
    assert_eq!(hp & 1, 1);
    assert_eq!(s.read_tree(&json!({"includeDeletedTasks": true})).unwrap()["deletedTasks"][0]["taskId"], "old");
}

fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64 }

#[test]
fn remote_owner_rules_and_routing() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d, Some("srv1"));
    let a = dir(&d, "a"); let b = dir(&d, "b");
    assert_eq!(code(s.save_project(&json!({"roots": [a.clone(), b]})).unwrap_err()), "project.remote-single-root-required");
    let p = s.save_project(&json!({"roots": [a.clone()]})).unwrap();
    assert_eq!(p["hostId"], "srv1");
    assert_eq!(code(s.save_project(&json!({"id": p["id"], "roots": [dir(&d, "c")]})).unwrap_err()), "project.remote-root-immutable");
    assert_eq!(code(s.prepare_session(&json!({})).unwrap_err()), "project.remote-project-required");
    assert_eq!(code(s.read_projects(&json!({"hostId": "other"})).unwrap_err()), "project.host-offline");
}

#[test]
fn read_directory_and_call_dispatch() {
    let d = tempfile::tempdir().unwrap();
    let s = svc(&d, None);
    let root = dir(&d, "root");
    std::fs::create_dir_all(format!("{root}/sub")).unwrap();
    std::fs::write(format!("{root}/f.txt"), "x").unwrap();
    std::fs::write(format!("{root}/.hid"), "x").unwrap();
    let r = s.call("readDirectory", &[json!({"path": format!("{root}/./sub/..")})]).unwrap();
    assert_eq!(r["path"], root);
    let names: Vec<&str> = r["entries"].as_array().unwrap().iter().map(|e| e["name"].as_str().unwrap()).collect();
    assert_eq!(names, vec!["sub", "f.txt"]); // dirs first, hidden excluded
    assert_eq!(s.call("readDirectory", &[json!({"path": root, "includeHidden": true})]).unwrap()["entries"].as_array().unwrap().len(), 3);
    assert_eq!(code(s.call("readDirectory", &[json!({"path": "rel"})]).unwrap_err()), "project.absolute-path-required");
    assert!(matches!(s.call("nope", &[]), Err(ServiceError::UnknownMethod(_))));
    assert_eq!(normalize("/a/b/../c//d/."), "/a/c/d");
}
