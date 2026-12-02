use reev_data::db;
use reev_data::identity::*;
use reev_data::taskgroups::*;
use rusqlite::Connection;
use std::cell::Cell;

fn fixture() -> (tempfile::TempDir, Connection) {
    let d = tempfile::tempdir().unwrap();
    let mut c = db::open(&d.path().join("t.sqlite"), 25).unwrap();
    db::migrate_tasks_index(&mut c, &d.path().join("bk"), false).unwrap();
    (d, c)
}
fn task(id: &str, host: &str) -> GroupTaskRef {
    GroupTaskRef {
        task_id: id.into(),
        host_id: host.into(),
        workspace_path: "/repo".into(),
        workspace_identity: if host == "local" { None } else { Some("remote:server:other:/repo".into()) },
    }
}
fn local(id: &str) -> GroupTaskRef {
    task(id, "local")
}
fn node(t: &GroupTaskRef) -> GroupNode {
    GroupNode::Task(t.clone())
}
fn facts(ts: &[GroupTaskRef]) -> Vec<GroupTaskFact> {
    ts.iter().cloned().map(GroupTaskFact::new).collect()
}
fn mv(n: GroupNode, src: Option<&str>, dst: Option<&str>) -> MoveGroupNode {
    MoveGroupNode { node: n, source_group_id: src.map(Into::into), group_id: dst.map(Into::into), anchor: None }
}
fn repo(c: &Connection) -> TaskGroupRepository<'_> {
    let t = Box::leak(Box::new(Cell::new(100i64)));
    TaskGroupRepository::with_clock(c, || {
        t.set(t.get() + 1);
        t.get()
    })
}
fn err(r: reev_data::Result<()>) -> String {
    r.unwrap_err().to_string()
}
fn task_ids(order: &[OrderNode]) -> Vec<String> {
    order.iter().filter(|n| n.node_type == "task").map(|n| serde_json::from_str::<(String, String)>(&n.key).unwrap().1).collect()
}

#[test]
fn reads_legacy_empty_groups_without_bootstrap_or_writes() {
    let (_d, c) = fixture();
    c.execute_batch("INSERT INTO task_groups VALUES ('old','Old','blue',1,2)").unwrap();
    let n = |c: &Connection| c.query_row("SELECT total_changes()", [], |r| r.get::<_, i64>(0)).unwrap();
    let before = n(&c);
    let r = repo(&c);
    assert_eq!(r.read().unwrap().groups, vec![TaskGroup { id: "old".into(), title: "Old".into(), color: "blue".into(), created_at: 1, updated_at: 2 }]);
    assert_eq!(n(&c), before);
    assert_eq!(c.query_row("SELECT count(*) FROM task_group_workspace_bootstraps", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

#[test]
fn organizes_local_and_remote_tasks_independently_without_changing_task_facts() {
    let (_d, c) = fixture();
    let r = repo(&c);
    let (a, b) = (task("same", "local"), task("same", "remote:server:other"));
    r.admit(&facts(&[a.clone(), b.clone()]), None).unwrap();
    let g = r.save(None, Some("Mixed"), Some("purple")).unwrap();
    for t in [&a, &b] {
        r.move_node(&mv(node(t), None, Some(&g.id))).unwrap();
    }
    let s = r.read().unwrap();
    assert_eq!(s.members.len(), 2);
    assert_eq!(s.members.iter().map(|m| m.workspace_key.clone()).collect::<std::collections::HashSet<_>>().len(), 2);
    assert_eq!(c.query_row("SELECT count(*) FROM tasks", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    r.ungroup(&g.id).unwrap();
    assert!(r.read().unwrap().members.is_empty());
    assert_eq!(task_ids(&r.read().unwrap().order).len(), 2);
}

#[test]
fn preserves_invisible_members_and_rejects_stale_source_or_anchor_atomically() {
    let (_d, c) = fixture();
    let r = repo(&c);
    let (a, hidden, b) = (local("a"), local("hidden"), local("b"));
    r.admit(&facts(&[a.clone(), hidden.clone(), b.clone()]), None).unwrap();
    let first = r.save(None, Some("First"), None).unwrap();
    let second = r.save(None, Some("Second"), None).unwrap();
    for t in [&a, &hidden] {
        r.move_node(&mv(node(t), None, Some(&first.id))).unwrap();
    }
    r.move_node(&mv(node(&a), Some(&first.id), Some(&second.id))).unwrap();
    assert_eq!(r.read().unwrap().members.iter().find(|m| m.task_id == "hidden").unwrap().group_id, first.id);
    let before = r.read().unwrap();
    assert!(err(r.move_node(&mv(node(&a), Some(&first.id), None))).contains("stale"));
    let anchored = MoveGroupNode { anchor: Some(Anchor { node: node(&a), after: true }), ..mv(node(&b), None, Some(&first.id)) };
    assert!(err(r.move_node(&anchored)).contains("anchor"));
    assert_eq!(r.read().unwrap(), before);
}

#[test]
fn registers_system_tasks_once_and_never_undoes_explicit_ungrouping() {
    let (_d, c) = fixture();
    let r = repo(&c);
    let t = local("cron");
    r.admit(&facts(std::slice::from_ref(&t)), None).unwrap();
    let cron = |t: &GroupTaskRef| GroupTaskFact { cron_automation_id: Some("schedule".into()), ..GroupTaskFact::new(t.clone()) };
    r.admit(&[cron(&t)], None).unwrap();
    assert_eq!(r.read().unwrap().members[0].group_id, CRON_DEFAULT_GROUP_ID);
    r.move_node(&mv(node(&t), Some(CRON_DEFAULT_GROUP_ID), None)).unwrap();
    r.admit(&[cron(&t)], None).unwrap();
    assert!(r.read().unwrap().members.is_empty());
    r.ungroup(CRON_DEFAULT_GROUP_ID).unwrap();
    r.admit(&[cron(&t)], None).unwrap();
    assert!(r.read().unwrap().groups.is_empty());
}

#[test]
fn does_not_autoassign_a_late_system_marker_after_a_manual_placement() {
    let (_d, c) = fixture();
    let r = repo(&c);
    let t = local("manual");
    r.admit(&facts(std::slice::from_ref(&t)), None).unwrap();
    let g = r.save(None, Some("Manual"), None).unwrap();
    r.move_node(&mv(node(&t), None, Some(&g.id))).unwrap();
    r.move_node(&mv(node(&t), Some(&g.id), None)).unwrap();
    r.admit(&[GroupTaskFact { cron_automation_id: Some("late".into()), ..GroupTaskFact::new(t) }], None).unwrap();
    assert!(r.read().unwrap().members.is_empty());
}

#[test]
fn applies_creation_placement_once_and_falls_back_to_root_only_when_group_gone() {
    let (_d, c) = fixture();
    let r = repo(&c);
    let t = local("new");
    let g = r.save(None, Some("Draft"), None).unwrap();
    let p = Placement { task: t.clone(), group_id: Some(g.id.clone()), creation_id: "create-one".into() };
    r.admit(&facts(std::slice::from_ref(&t)), Some(&p)).unwrap();
    assert_eq!(r.read().unwrap().members.len(), 1);
    r.move_node(&mv(node(&t), Some(&g.id), None)).unwrap();
    r.admit(&facts(std::slice::from_ref(&t)), Some(&p)).unwrap();
    assert!(r.read().unwrap().members.is_empty());
    r.ungroup(&g.id).unwrap();
    let late = local("late");
    r.admit(&facts(std::slice::from_ref(&late)), Some(&Placement { task: late, creation_id: "create-two".into(), ..p })).unwrap();
    let s = r.read().unwrap();
    assert!(s.members.is_empty() && s.groups.is_empty());
}

#[test]
fn keeps_archive_membership_but_removes_only_explicitly_deleted_references() {
    let (_d, c) = fixture();
    let r = repo(&c);
    let t = local("kept");
    let g = r.save(None, Some("Keep"), None).unwrap();
    r.admit(&facts(std::slice::from_ref(&t)), Some(&Placement { task: t.clone(), group_id: Some(g.id.clone()), creation_id: "create".into() })).unwrap();
    r.admit(&[GroupTaskFact { archived: true, ..GroupTaskFact::new(t.clone()) }], None).unwrap();
    r.admit(&[], None).unwrap();
    assert_eq!(r.read().unwrap().members.len(), 1);
    r.admit(&[GroupTaskFact { deleted: true, ..GroupTaskFact::new(t.clone()) }], None).unwrap();
    let s = r.read().unwrap();
    assert!(s.members.is_empty() && task_ids(&s.order).is_empty());
    // tombstone: a later projection without `deleted` must not re-admit into the order
    r.admit(&facts(&[t]), None).unwrap();
    assert!(task_ids(&r.read().unwrap().order).is_empty(), "tombstone admission row: no new top slot");
}

#[test]
fn ungroups_at_the_original_block_position_including_hidden_members() {
    let (_d, c) = fixture();
    let r = repo(&c);
    let refs = [local("a"), local("hidden"), local("tail")];
    r.admit(&facts(&refs), None).unwrap();
    let g = r.save(None, Some("Block"), None).unwrap();
    for t in &refs[..2] {
        r.move_node(&mv(node(t), None, Some(&g.id))).unwrap();
    }
    r.ungroup(&g.id).unwrap();
    let mut order: Vec<_> = r.read().unwrap().order.into_iter().filter(|n| n.node_type == "task").collect();
    order.sort_by_key(|n| n.sort_order);
    assert_eq!(task_ids(&order), ["hidden", "a", "tail"]);
}

#[test]
fn initial_discovery_keeps_newest_created_first_without_reordering_known_tasks() {
    let (_d, c) = fixture();
    let r = repo(&c);
    let f = |id: &str, at: i64| GroupTaskFact { created_at: Some(at), ..GroupTaskFact::new(local(id)) };
    r.admit(&[f("new", 30), f("old", 10), f("middle", 20)], None).unwrap();
    assert_eq!(task_ids(&r.read().unwrap().order), ["new", "middle", "old"]);
    let before = r.read().unwrap();
    r.admit(&[f("old", 10), f("new", 30)], None).unwrap();
    assert_eq!(r.read().unwrap(), before);
}

#[test]
fn save_rules_title_trim_required_color_default_and_not_found() {
    let (_d, c) = fixture();
    let r = repo(&c);
    assert_eq!(r.save(None, None, None).unwrap().title, "New group");
    assert_eq!(r.save(None, Some("  Spaced  "), None).unwrap().title, "Spaced");
    assert!(r.save(None, Some("   "), None).unwrap_err().to_string().contains("title-required"));
    assert!(r.save(Some("nope"), Some("x"), None).unwrap_err().to_string().contains("not-found"));
    let g = r.save(None, Some("G"), Some("red")).unwrap();
    let g2 = r.save(Some(&g.id), None, None).unwrap();
    assert_eq!((g2.title.as_str(), g2.color.as_str(), g2.created_at), ("G", "red", g.created_at));
    // new groups go to the top of the root order
    let s = r.read().unwrap();
    assert_eq!(s.order.iter().filter(|n| n.node_type == "group").count(), 3);
}

struct Host<'a> {
    known: Vec<GroupTaskFact>,
    changes: &'a Cell<u32>,
}
impl ServiceHost for Host<'_> {
    fn resolve_tasks(&self, refs: &[GroupTaskRef]) -> reev_data::Result<Vec<GroupTaskFact>> {
        Ok(self.known.iter().filter(|k| refs.iter().any(|r| r.task_id == k.task.task_id)).cloned().collect())
    }
    fn after_change(&self) -> reev_data::Result<()> {
        self.changes.set(self.changes.get() + 1);
        Ok(())
    }
}

#[test]
fn service_validates_identities_and_current_task_facts_before_write() {
    let (_d, c) = fixture();
    let changes = Cell::new(0);
    let real = local("real");
    let svc = TaskGroupService { db: &c, host: Host { known: facts(std::slice::from_ref(&real)), changes: &changes } };
    let g = svc.save(None, Some("Target"), None).unwrap();
    assert_eq!(changes.get(), 1);
    assert!(err(svc.move_node(&mv(node(&local("missing")), None, Some(&g.id)))).contains("unavailable"));
    let wrong = GroupTaskRef { host_id: "wrong".into(), ..real.clone() };
    assert!(err(svc.admit(&[wrong], None)).contains("mismatch"));
    svc.admit(std::slice::from_ref(&real), None).unwrap();
    svc.move_node(&mv(node(&real), None, Some(&g.id))).unwrap();
    assert_eq!(svc.read().unwrap().members.len(), 1);
    // admit of an already-known task changes nothing -> no afterChange
    let n = changes.get();
    svc.admit(&[real], None).unwrap();
    assert_eq!(changes.get(), n);
}

#[test]
fn service_rejects_mismatched_authority_result_and_archived_or_deleted_facts() {
    let (_d, c) = fixture();
    let changes = Cell::new(0);
    let requested = local("requested");
    let wrong_path = GroupTaskRef { workspace_path: "/wrong".into(), ..requested.clone() };
    let svc = TaskGroupService { db: &c, host: Host { known: facts(&[wrong_path]), changes: &changes } };
    let g = svc.save(None, Some("Target"), None).unwrap();
    assert!(err(svc.move_node(&mv(node(&requested), None, Some(&g.id)))).contains("unavailable"));
    assert!(svc.read().unwrap().members.is_empty());
    let archived = GroupTaskFact { archived: true, ..GroupTaskFact::new(requested.clone()) };
    let svc = TaskGroupService { db: &c, host: Host { known: vec![archived], changes: &changes } };
    assert!(err(svc.move_node(&mv(node(&requested), None, Some(&g.id)))).contains("unavailable"));
    // service input validation
    assert!(svc.save(None, Some("x"), Some("pink")).is_err());
    assert!(svc.save(None, Some(&"x".repeat(201)), None).is_err());
    assert!(svc.ungroup("").is_err());
}

#[test]
fn identity_helpers_match_ts() {
    assert_eq!(resolve_workspace_key("/p", Some("  remote:server:s:/p ")), "remote:server:s:/p");
    assert_eq!(resolve_workspace_key("/p", Some("   ")), "/p");
    assert_eq!(remote_host_id_from_workspace_identity("remote:server:other:/repo").as_deref(), Some("remote:server:other"));
    assert_eq!(remote_host_id_from_workspace_identity("remote:ssh:h:22:u:/a/b").as_deref(), Some("remote:ssh:h:22:u"));
    assert_eq!(remote_host_id_from_workspace_identity("remote:wsl:Ubuntu:/a").as_deref(), Some("remote:wsl:Ubuntu"));
    assert_eq!(remote_host_id_from_workspace_identity("remote:wsl:Ubuntu:bob:/a").as_deref(), Some("remote:wsl:Ubuntu:bob"));
    assert_eq!(remote_host_id_from_workspace_identity("remote:docker:c:/a:b").as_deref(), Some("remote:docker:c"));
    assert!(remote_host_id_from_workspace_identity("/local/path").is_none());
    assert!(remote_host_id_from_workspace_identity("remote:ssh:h:22:u").is_none());
    assert!(remote_host_id_from_workspace_identity("remote:foo:x:/a").is_none());
    assert!(remote_host_id_from_workspace_identity("remote::x:/a").is_none());
    assert_eq!(group_task_key(&local("t")), r#"["/repo","t"]"#);
}
