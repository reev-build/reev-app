//! Port of `packages/services/src/remote-projects/contract.test.ts` against the Rust service.
use reev_services::error::ServiceError;
use reev_services::remote_projects::RemoteProjectsService;
use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

struct T {
    svc: RemoteProjectsService,
    changes: Arc<AtomicUsize>,
}

fn target() -> Value {
    json!({"kind": "ssh", "host": "example.test", "username": "user"})
}
fn project() -> Value {
    json!({"projectId": "p", "name": "Remote", "roots": [{"rootPath": "/repo", "position": 0, "isPrimary": true}]})
}

/// TS fixture: migrated in-memory DB, `now = () => 100`, one saved ssh host `source`.
fn fixture() -> T {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch("PRAGMA foreign_keys=ON").unwrap();
    reev_services::project::add_project_schema(&conn).unwrap();
    let svc = RemoteProjectsService::from_connection(conn, true).with_clock(Box::new(|| 100));
    let t = T { svc, changes: Arc::new(AtomicUsize::new(0)) };
    t.call("saveHost", &[json!({"id": "source", "target": target()})]).unwrap();
    t
}

impl T {
    fn call(&self, m: &str, a: &[Value]) -> Result<Value, ServiceError> {
        let c = self.changes.clone();
        self.svc.call(m, a, &move || {
            c.fetch_add(1, Ordering::SeqCst);
        })
    }
    fn sql(&self, sql: &str, params: &[&dyn rusqlite::ToSql]) {
        self.svc.connection().lock().unwrap().execute(sql, params).unwrap();
    }
    fn query<T>(&self, sql: &str, f: impl FnOnce(&rusqlite::Row) -> rusqlite::Result<T>) -> Option<T> {
        self.svc.connection().lock().unwrap().query_row(sql, [], f).optional().unwrap()
    }
    fn changed(&self) -> usize {
        self.changes.load(Ordering::SeqCst)
    }
    fn directory(&self) -> Value {
        self.call("readDirectory", &[]).unwrap()
    }
}

fn code(e: ServiceError) -> String {
    match e {
        ServiceError::Project(m) | ServiceError::Invalid(m) => m,
        other => other.to_string(),
    }
}

#[test]
fn owner_only_client_reads_empty_without_touching_storage() {
    let conn = Connection::open_in_memory().unwrap();
    reev_services::project::add_project_schema(&conn).unwrap();
    let svc = RemoteProjectsService::from_connection(conn, false);
    let dir = svc.call("readDirectory", &[], &|| {}).unwrap();
    assert_eq!(dir, json!({"hosts": [], "entries": []}));
    let e = svc
        .call("saveHost", &[json!({"id": "remote:server:s", "target": {"kind": "docker", "container": "s"}})], &|| {})
        .unwrap_err();
    assert_eq!(code(e), "remote-project.controller-only");
    let e = svc.call("removeEntry", &[json!("entry")], &|| {}).unwrap_err();
    assert_eq!(code(e), "remote-project.controller-only");
}

#[test]
fn connect_host_needs_registered_host_then_a_connector() {
    let t = fixture();
    let e = t.call("connectHost", &[json!("missing")]).unwrap_err();
    assert_eq!(code(e), "remote-project.host-not-found");
    // The hub wires no connection manager, so the existing host reports the assembly gap.
    let e = t.call("connectHost", &[json!("source")]).unwrap_err();
    assert_eq!(code(e), "remote-project.connector-unavailable");
}

#[test]
fn dedupes_legacy_cwd_entries_only_after_matching_cas_resolves() {
    let t = fixture();
    let retained = t.call("addEntry", &[json!({"hostId": "source", "project": project()})]).unwrap();
    t.sql(
        "INSERT INTO remote_project_entries(entry_id,host_id,cached_name,cached_roots_json) VALUES('legacy','source','old','[]')",
        &[],
    );
    // Wrong CAS version: no write, both entries stay.
    let r = t.call("refreshEntry", &[json!({"entryId": "legacy", "expectedLastSyncedAt": 1, "project": project()})]).unwrap();
    assert_eq!(r, json!(false));
    assert_eq!(t.directory()["entries"].as_array().unwrap().len(), 2);
    // Matching CAS: the legacy entry resolves to the retained project and is dropped.
    let r = t.call("refreshEntry", &[json!({"entryId": "legacy", "expectedLastSyncedAt": Value::Null, "project": project()})]).unwrap();
    assert_eq!(r, json!(true));
    assert_eq!(t.directory()["entries"].as_array().unwrap(), &vec![retained]);
    // The old ID is dead now.
    let r = t.call("refreshEntry", &[json!({"entryId": "legacy", "expectedLastSyncedAt": Value::Null, "project": project()})]).unwrap();
    assert_eq!(r, json!(false));
}

#[test]
fn binds_address_alias_atomically_retaining_stable_entries() {
    let t = fixture();
    let pending = t.directory()["hosts"][0].clone();
    t.call("saveHost", &[json!({"id": "remote:server:s", "target": target()})]).unwrap();
    let retained = t.call("addEntry", &[json!({"hostId": "remote:server:s", "project": project()})]).unwrap();
    let duplicate = t.call("addEntry", &[json!({"hostId": "source", "project": project()})]).unwrap();
    let mut p2 = project();
    p2["projectId"] = json!("p2");
    let legacy = t.call("addEntry", &[json!({"hostId": "source", "project": p2})]).unwrap();
    let bound = t
        .call(
            "bindHost",
            &[json!({"id": pending["id"], "membershipId": pending["membershipId"], "resolvedId": "remote:server:s"})],
        )
        .unwrap();
    assert_eq!(bound["id"], json!("remote:server:s"));
    let dir = t.directory();
    assert_eq!(dir["hosts"].as_array().unwrap().len(), 1);
    let mut ids: Vec<String> = dir["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_string())
        .collect();
    ids.sort();
    let mut want = vec![
        retained["id"].as_str().unwrap().to_string(),
        legacy["id"].as_str().unwrap().to_string(),
    ];
    want.sort();
    assert_eq!(ids, want);
    assert!(dir["entries"].as_array().unwrap().iter().all(|e| e["hostId"] == json!("remote:server:s")));
    // The dropped duplicate's ID is dead for late refreshes.
    let r = t
        .call(
            "refreshEntry",
            &[json!({"entryId": duplicate["id"], "expectedLastSyncedAt": duplicate["lastSyncedAt"], "project": project()})],
        )
        .unwrap();
    assert_eq!(r, json!(false));
}

#[test]
fn does_not_bind_removed_and_readded_membership() {
    let t = fixture();
    let old = t.directory()["hosts"][0].clone();
    t.call("removeHost", &[old["id"].clone()]).unwrap();
    let bind = t.call(
        "bindHost",
        &[json!({"id": old["id"], "membershipId": old["membershipId"], "resolvedId": "remote:server:old"})],
    );
    assert_eq!(bind.unwrap(), Value::Null);
    let fresh = t.call("saveHost", &[json!({"id": old["id"], "target": target()})]).unwrap();
    assert_ne!(fresh["membershipId"], old["membershipId"]);
    let bind = t.call(
        "bindHost",
        &[json!({"id": old["id"], "membershipId": old["membershipId"], "resolvedId": "remote:server:old"})],
    );
    assert_eq!(bind.unwrap(), Value::Null);
    let hosts = t.directory()["hosts"].as_array().unwrap().clone();
    assert_eq!(hosts.len(), 1);
    assert_eq!(hosts[0]["id"], old["id"]);
}

#[test]
fn rejects_transplant_between_distinct_stable_sources() {
    let t = fixture();
    let host = t.call("saveHost", &[json!({"id": "remote:server:a", "target": target()})]).unwrap();
    let e = t
        .call(
            "bindHost",
            &[json!({"id": host["id"], "membershipId": host["membershipId"], "resolvedId": "remote:server:b"})],
        )
        .unwrap_err();
    assert_eq!(code(e), "remote-project.source-identity-changed");
}

#[test]
fn confirmed_distinct_source_keeps_old_entries() {
    let t = fixture();
    let old = t.call("saveHost", &[json!({"id": "remote:server:a", "target": target()})]).unwrap();
    let entry = t.call("addEntry", &[json!({"hostId": old["id"], "project": project()})]).unwrap();
    let next = t
        .call(
            "bindHost",
            &[json!({"id": old["id"], "membershipId": old["membershipId"], "resolvedId": "remote:server:b", "createDistinctHost": true})],
        )
        .unwrap();
    assert_eq!(next["id"], json!("remote:server:b"));
    assert_ne!(next["membershipId"], old["membershipId"]);
    assert_eq!(t.directory()["entries"].as_array().unwrap(), &vec![entry]);
    t.call("removeHost", &[old["id"].clone()]).unwrap();
    let bind = t.call(
        "bindHost",
        &[json!({"id": old["id"], "membershipId": old["membershipId"], "resolvedId": "remote:server:c", "createDistinctHost": true})],
    );
    assert_eq!(bind.unwrap(), Value::Null);
}

#[test]
fn no_resurrect_on_late_refresh_and_no_overwrite_of_readd() {
    let t = fixture();
    let old = t.call("addEntry", &[json!({"hostId": "source", "project": project()})]).unwrap();
    t.call("removeEntry", &[old["id"].clone()]).unwrap();
    let r = t
        .call(
            "refreshEntry",
            &[json!({"entryId": old["id"], "expectedLastSyncedAt": old["lastSyncedAt"], "project": project()})],
        )
        .unwrap();
    assert_eq!(r, json!(false));
    assert_eq!(t.directory()["entries"].as_array().unwrap().len(), 0);
    let next = t.call("addEntry", &[json!({"hostId": "source", "project": project()})]).unwrap();
    assert_ne!(next["id"], old["id"]);
    let mut stale = project();
    stale["name"] = json!("stale");
    let r = t
        .call(
            "refreshEntry",
            &[json!({"entryId": old["id"], "expectedLastSyncedAt": old["lastSyncedAt"], "project": stale})],
        )
        .unwrap();
    assert_eq!(r, json!(false));
    assert_eq!(t.directory()["entries"][0]["name"], json!("Remote"));
}

#[test]
fn compares_versions_even_when_clock_is_constant() {
    let t = fixture();
    let entry = t.call("addEntry", &[json!({"hostId": "source", "project": project()})]).unwrap();
    let mut input = json!({"entryId": entry["id"], "expectedLastSyncedAt": entry["lastSyncedAt"]});
    let mut newer = project();
    newer["name"] = json!("new");
    input["project"] = newer;
    assert_eq!(t.call("refreshEntry", &[input.clone()]).unwrap(), json!(true));
    let mut stale = project();
    stale["name"] = json!("stale");
    input["project"] = stale;
    assert_eq!(t.call("refreshEntry", &[input]).unwrap(), json!(false));
    assert_eq!(t.directory()["entries"][0]["name"], json!("new"));
}

#[test]
fn remove_host_keeps_other_hosts_and_authoritative_projects() {
    let t = fixture();
    t.call("saveHost", &[json!({"id": "second", "target": target()})]).unwrap();
    t.call("addEntry", &[json!({"hostId": "source", "project": project()})]).unwrap();
    t.call("addEntry", &[json!({"hostId": "second", "project": project()})]).unwrap();
    t.sql("INSERT INTO hosts(host_id,kind,position) VALUES('local','local',-1)", &[]);
    t.sql(
        "INSERT INTO projects(project_id,host_id,name,position,created_at,updated_at) VALUES('local-p','local','Local',0,1,1)",
        &[],
    );
    t.call("removeHost", &[json!("source")]).unwrap();
    let dir = t.directory();
    let hosts: Vec<&str> = dir["hosts"].as_array().unwrap().iter().map(|h| h["id"].as_str().unwrap()).collect();
    assert_eq!(hosts, vec!["second"]);
    assert!(dir["entries"].as_array().unwrap().iter().all(|e| e["hostId"] == json!("second")));
    let pid: String = t.query("SELECT project_id FROM projects", |r| r.get(0)).unwrap();
    assert_eq!(pid, "local-p");
    let e = t.call("removeHost", &[json!("local")]).unwrap_err();
    assert_eq!(code(e), "remote-project.local-host");
}

#[test]
fn remove_host_with_authoritative_projects_is_rejected() {
    let t = fixture();
    t.sql(
        "INSERT INTO projects(project_id,host_id,name,position,created_at,updated_at) VALUES('p1','source','A',0,1,1)",
        &[],
    );
    let e = t.call("removeHost", &[json!("source")]).unwrap_err();
    assert_eq!(code(e), "remote-project.authoritative-host");
}

#[test]
fn readd_keeps_entry_id() {
    let t = fixture();
    let first = t.call("addEntry", &[json!({"hostId": "source", "project": project()})]).unwrap();
    let mut renamed = project();
    renamed["name"] = json!("renamed");
    let again = t.call("addEntry", &[json!({"hostId": "source", "project": renamed})]).unwrap();
    assert_eq!(again["id"], first["id"]);
    assert_eq!(t.directory()["entries"].as_array().unwrap().len(), 1);
}

#[test]
fn shadow_hosts_are_hidden_and_do_not_count_toward_capacity() {
    let t = fixture();
    for n in 0..30 {
        t.sql(&format!("INSERT INTO hosts(host_id,kind) VALUES ('shadow-{n}','ssh')"), &[]);
    }
    let hosts = t.directory()["hosts"].as_array().unwrap().clone();
    assert_eq!(hosts.len(), 1);
    assert_eq!(hosts[0]["id"], json!("source"));
    for n in 1..20 {
        t.call("saveHost", &[json!({"id": format!("retained-{n}"), "target": target()})]).unwrap();
    }
    let e = t.call("saveHost", &[json!({"id": "shadow-1", "target": target()})]).unwrap_err();
    assert_eq!(code(e), "remote-project.host-limit");
}

#[test]
fn unchanged_refresh_advances_version_without_broadcast() {
    let t = fixture();
    let entry = t.call("addEntry", &[json!({"hostId": "source", "project": project()})]).unwrap();
    let before = t.changed();
    let r = t
        .call(
            "refreshEntry",
            &[json!({"entryId": entry["id"], "expectedLastSyncedAt": entry["lastSyncedAt"], "project": project()})],
        )
        .unwrap();
    assert_eq!(r, json!(true));
    assert_eq!(t.changed(), before);
    let current = t.directory()["entries"][0].clone();
    assert!(current["lastSyncedAt"].as_i64().unwrap() > entry["lastSyncedAt"].as_i64().unwrap());
    let r = t
        .call(
            "refreshEntry",
            &[json!({"entryId": entry["id"], "expectedLastSyncedAt": entry["lastSyncedAt"], "project": project()})],
        )
        .unwrap();
    assert_eq!(r, json!(false));
}

#[test]
fn capacity_is_atomic_and_existing_hosts_can_be_edited() {
    let t = fixture();
    for n in 1..20 {
        t.call("saveHost", &[json!({"id": format!("host-{n}"), "target": target()})]).unwrap();
    }
    let e = t.call("saveHost", &[json!({"id": "overflow", "target": target()})]).unwrap_err();
    assert_eq!(code(e), "remote-project.host-limit");
    let mut updated = target();
    updated["host"] = json!("updated");
    t.call("saveHost", &[json!({"id": "source", "target": updated})]).unwrap();
    let hosts = t.directory()["hosts"].as_array().unwrap().clone();
    assert_eq!(hosts.len(), 20);
    let source = hosts.iter().find(|h| h["id"] == json!("source")).unwrap();
    assert_eq!(source["target"]["host"], json!("updated"));
}

#[test]
fn rejects_credentials_and_malformed_cache_before_writing() {
    let t = fixture();
    let before = t.changed();
    let mut secret = target();
    secret["password"] = json!("secret");
    assert!(t.call("saveHost", &[json!({"id": "secret", "target": secret})]).is_err());
    assert!(t.call("addEntry", &[json!({"hostId": "missing", "project": project()})]).is_err());
    let mut bad = project();
    bad["roots"] = json!([{"rootPath": "/repo", "position": 0, "isPrimary": false}]);
    assert!(t.call("addEntry", &[json!({"hostId": "source", "project": bad})]).is_err());
    assert_eq!(t.changed(), before);
}

#[test]
fn validates_target_shapes() {
    let t = fixture();
    // wsl/docker/server kinds pass strict validation.
    for target in [
        json!({"kind": "wsl", "distro": "Ubuntu"}),
        json!({"kind": "docker", "container": "dev"}),
        json!({"kind": "server", "url": "https://example.test", "name": "box"}),
    ] {
        let id = format!("h-{}", target["kind"].as_str().unwrap());
        t.call("saveHost", &[json!({"id": id, "target": target})]).unwrap();
    }
    // Bad port, unknown key, bad URL all rejected.
    let mut bad_port = target();
    bad_port["port"] = json!(70000);
    assert!(t.call("saveHost", &[json!({"id": "x1", "target": bad_port})]).is_err());
    let mut unknown = target();
    unknown["token"] = json!("t");
    assert!(t.call("saveHost", &[json!({"id": "x2", "target": unknown})]).is_err());
    assert!(t
        .call("saveHost", &[json!({"id": "x3", "target": {"kind": "server", "url": "not a url"}})])
        .is_err());
    assert!(t
        .call("saveHost", &[json!({"id": "x4", "target": {"kind": "ftp"}})])
        .is_err());
}

#[test]
fn bind_server_target_fixes_server_id() {
    let t = fixture();
    // URL alias (no serverId yet): binding to a stable Source updates the saved target.
    let alias = t
        .call(
            "saveHost",
            &[json!({"id": "remote:server:pending", "target": {"kind": "server", "url": "https://box.test"}})],
        )
        .unwrap();
    let bound = t
        .call(
            "bindHost",
            &[json!({"id": alias["id"], "membershipId": alias["membershipId"], "resolvedId": "remote:server:box"})],
        )
        .unwrap();
    assert_eq!(bound["id"], json!("remote:server:box"));
    assert_eq!(bound["target"]["serverId"], json!("box"));
    // Alias merged away; membership preserved.
    assert_eq!(bound["membershipId"], alias["membershipId"]);
}

#[test]
fn add_entry_checks_expected_membership() {
    let t = fixture();
    let host = t.directory()["hosts"][0].clone();
    let e = t
        .call(
            "addEntry",
            &[json!({"hostId": "source", "expectedMembershipId": "other", "project": project()})],
        )
        .unwrap_err();
    assert_eq!(code(e), "remote-project.host-removed");
    let ok = t
        .call(
            "addEntry",
            &[json!({"hostId": "source", "expectedMembershipId": host["membershipId"], "project": project()})],
        )
        .unwrap();
    assert_eq!(ok["projectId"], json!("p"));
}
