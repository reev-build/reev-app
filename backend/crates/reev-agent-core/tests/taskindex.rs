use reev_agent_core::taskindex::*;
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

fn setup(n: usize) -> (TaskIndex, Vec<String>, Arc<AtomicU64>) {
    let store: Arc<dyn SessionStore> = Arc::new(MemStore::new());
    let e = Engine::new(EngineConfig::new(store.clone(), Arc::new(ScriptedModel::new(vec![])), Arc::new(FakeTools)));
    let ids: Vec<String> = (0..n).map(|i| e.handle("session/create", json!({"cwd": if i == 2 { "/other" } else { "/w" }, "title": format!("مهمة {i}")})).unwrap()["sessionId"].as_str().unwrap().to_string()).collect();
    let clock = Arc::new(AtomicU64::new(1000));
    let c = clock.clone();
    (TaskIndex::new(store, None).with_clock(move || c.load(Ordering::SeqCst)), ids, clock)
}

#[test]
fn archived_at_stamps_only_on_zero_to_one_and_clears_on_unarchive() {
    let (t, ids, clock) = setup(1);
    let a = StatePatch { archived: Some(true), ..Default::default() };
    assert_eq!(t.update_task_state(&ids[0], &a).unwrap().archived_at, Some(1000));
    clock.store(5000, Ordering::SeqCst);
    assert_eq!(t.update_task_state(&ids[0], &a).unwrap().archived_at, Some(1000), "re-archive keeps the stamp");
    let s = t.update_task_state(&ids[0], &StatePatch { archived: Some(false), ..Default::default() }).unwrap();
    assert_eq!((s.archived, s.archived_at), (false, None));
    assert_eq!(t.update_task_state(&ids[0], &a).unwrap().archived_at, Some(5000), "next archive gets a new stamp");
}

#[test]
fn unread_marker_is_monotonic_and_watermark_survives_clear() {
    let (t, ids, _) = setup(1);
    let set = |v| t.update_task_state(&ids[0], &StatePatch { unread_at: Some(Some(v)), ..Default::default() }).unwrap();
    assert_eq!(set(100).unread_at, Some(100));
    assert_eq!(set(100).unread_at, Some(101), "same-ms marker still moves forward");
    assert_eq!(set(50).unread_at, Some(102));
    let (s, cleared) = t.clear_unread_if_matches(&ids[0], 999).unwrap();
    assert!(!cleared && s.unread_at == Some(102));
    let (s, cleared) = t.clear_unread_if_matches(&ids[0], 102).unwrap();
    assert!(cleared && s.unread_at.is_none() && s.last_unread_at == 102);
    assert_eq!(set(10).unread_at, Some(103), "stale clock cannot reuse an old marker");
    let s = t.update_task_state(&ids[0], &StatePatch { unread_at: Some(None), ..Default::default() }).unwrap();
    assert_eq!((s.unread_at, s.last_unread_at), (None, 103));
}

#[test]
fn unknown_or_deleted_task_errors() {
    let (t, ids, _) = setup(1);
    assert!(t.update_task_state("nope", &StatePatch::default()).is_err());
    t.update_task_state(&ids[0], &StatePatch { archived: Some(true), ..Default::default() }).unwrap();
    assert!(t.delete_archived_task(&ids[0]).is_some());
    assert!(t.update_task_state(&ids[0], &StatePatch::default()).is_err());
    assert_eq!(t.list_deleted_task_ids(), vec![ids[0].clone()]);
}

#[test]
fn delete_archived_requires_archived_and_expiry_uses_stamp() {
    let (t, ids, clock) = setup(3);
    assert!(t.delete_archived_task(&ids[0]).is_none(), "not archived");
    for i in [0, 1] {
        t.update_task_state(&ids[i], &StatePatch { archived: Some(true), ..Default::default() }).unwrap();
    }
    t.update_task_state(&ids[1], &StatePatch { pinned: Some(true), ..Default::default() }).unwrap();
    clock.store(1000 + 10_000, Ordering::SeqCst);
    assert!(t.delete_expired_archived(20_000).is_empty());
    let gone = t.delete_expired_archived(10_000);
    assert_eq!(gone, vec![ids[0].clone()], "pinned archived task is kept");
}

#[test]
fn presentation_takes_only_allowed_keys() {
    let (t, ids, _) = setup(1);
    let s = t.update_task_presentation(&ids[0], &json!({"mode": "plan", "title": "x", "deleted": true, "model": "m"}), Some("نص للبحث")).unwrap();
    assert_eq!(s.presentation.len(), 2);
    assert!(!s.deleted);
    assert!(t.update_task_presentation("nope", &json!({}), None).is_none());
    let s = t.update_task_presentation(&ids[0], &json!({"model": null}), None).unwrap();
    assert!(!s.presentation.contains_key("model"));
    assert_eq!(s.searchable_text, "نص للبحث");
}

#[test]
fn query_filters_kind_search_workspace_and_limit() {
    let (t, ids, _) = setup(3);
    t.update_task_state(&ids[0], &StatePatch { pinned: Some(true), ..Default::default() }).unwrap();
    t.update_task_state(&ids[1], &StatePatch { archived: Some(true), ..Default::default() }).unwrap();
    t.update_task_presentation(&ids[2], &json!({}), Some("fix the parser")).unwrap();
    let q = |kind, search: Option<&str>, ws: &[&str], limit| TaskQuery { kind, search: search.map(String::from), sort_by: SortBy::Updated, limit, workspaces: ws.iter().map(|s| s.to_string()).collect() };
    assert_eq!(t.query_task_list(&q(ListKind::Pinned, None, &["/w"], None)).total, 1);
    assert_eq!(t.query_task_list(&q(ListKind::Archived, None, &["/w"], None)).items[0].meta.session_id, ids[1]);
    let r = t.query_task_list(&q(ListKind::Recent, None, &["/w", "/other"], None));
    assert_eq!(r.total, 1);
    assert_eq!(t.query_task_list(&q(ListKind::Recent, Some("PARSER"), &["/other"], None)).total, 1);
    assert_eq!(t.query_task_list(&q(ListKind::Recent, Some("مهمة 2"), &["/other"], None)).total, 1, "Arabic title search");
    assert_eq!(t.query_task_list(&q(ListKind::Recent, None, &[], None)).total, 0, "no scopes, no rows");
    assert_eq!(t.query_task_list(&q(ListKind::Recent, None, &["/w"], None)).total, 0);
    let (t2, _, _) = setup(3);
    let l = t2.query_task_list(&q(ListKind::Recent, None, &["/w", "/other"], Some(2)));
    assert_eq!((l.items.len(), l.total, l.has_more), (2, 3, true));
    assert_eq!(l.items[0].to_json()["pinned"], false);
}

#[test]
fn state_persists_to_the_sidecar() {
    let dir = std::env::temp_dir().join(format!("ti-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("index.json");
    let store: Arc<dyn SessionStore> = Arc::new(MemStore::new());
    let e = Engine::new(EngineConfig::new(store.clone(), Arc::new(ScriptedModel::new(vec![])), Arc::new(FakeTools)));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    TaskIndex::new(store.clone(), Some(p.clone())).update_task_state(&id, &StatePatch { pinned: Some(true), unread_at: Some(Some(7)), ..Default::default() }).unwrap();
    let again = TaskIndex::new(store, Some(p));
    let s = again.state(&id);
    assert!(s.pinned);
    assert_eq!((s.unread_at, s.last_unread_at), (Some(7), 7));
}
