use reev_snapshots::*;
use std::fs;
use std::path::{Path, PathBuf};

struct Env {
    _d: tempfile::TempDir,
    root: PathBuf,
    store: SnapshotStore,
}
fn env(cfg: Config) -> Env {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("ws");
    fs::create_dir_all(&root).unwrap();
    let store = SnapshotStore::open(&d.path().join("store"), cfg).unwrap().with_clock(|| 1_000_000_000);
    Env { _d: d, root, store }
}
fn req<'a>(root: &'a Path, turn: &'a str, paths: &'a [PathBuf]) -> SnapshotRequest<'a> {
    SnapshotRequest { session_id: "s1", turn_id: turn, workspace_root: root, paths, label: None }
}
fn p(s: &str) -> PathBuf {
    PathBuf::from(s)
}
fn after(e: &mut Env, turn: &str, paths: &[PathBuf]) {
    e.store.record_after_edit("s1", turn, &e.root.clone(), paths).unwrap();
}

#[test]
fn snapshot_edit_restore_roundtrip_incl_new_and_nested_files() {
    let mut e = env(Config::default());
    fs::write(e.root.join("a.txt"), "one").unwrap();
    fs::create_dir_all(e.root.join("d")).unwrap();
    fs::write(e.root.join("d/b.txt"), "bee").unwrap();
    let paths = [p("a.txt"), p("d/b.txt"), p("new.txt")];
    let out = e.store.snapshot_before_edit(&req(&e.root, "t1", &paths)).unwrap();
    assert_eq!(out.recorded.len(), 3);
    fs::write(e.root.join("a.txt"), "CHANGED").unwrap();
    fs::remove_file(e.root.join("d/b.txt")).unwrap();
    fs::remove_dir(e.root.join("d")).unwrap();
    fs::write(e.root.join("new.txt"), "created later").unwrap();
    after(&mut e, "t1", &paths);
    let dry = e.store.restore(out.id, &RestoreOpts { dry_run: true, ..Default::default() }).unwrap();
    assert_eq!(dry.would_restore, ["a.txt", "d/b.txt"]);
    assert_eq!(dry.would_delete, ["new.txt"]);
    assert!(dry.restored.is_empty() && dry.deleted.is_empty());
    assert!(e.root.join("new.txt").exists());
    assert_eq!(fs::read_to_string(e.root.join("a.txt")).unwrap(), "CHANGED");
    let rep = e.store.restore(out.id, &RestoreOpts::default()).unwrap();
    assert_eq!(rep.restored, ["a.txt", "d/b.txt"]);
    assert_eq!(rep.deleted, ["new.txt"]);
    assert_eq!(fs::read_to_string(e.root.join("a.txt")).unwrap(), "one");
    assert_eq!(fs::read_to_string(e.root.join("d/b.txt")).unwrap(), "bee");
    assert!(!e.root.join("new.txt").exists());
    let again = e.store.restore(out.id, &RestoreOpts::default()).unwrap();
    assert_eq!(again.unchanged.len(), 3); // incl. the tombstoned new file (already absent)
    assert!(again.restored.is_empty());
    assert!(rep.complete());
}

#[test]
fn same_turn_merges_and_first_record_wins() {
    let mut e = env(Config::default());
    fs::write(e.root.join("a.txt"), "v1").unwrap();
    let a = e.store.snapshot_before_edit(&req(&e.root, "t1", &[p("a.txt")])).unwrap();
    fs::write(e.root.join("a.txt"), "v2").unwrap();
    let b = e.store.snapshot_before_edit(&req(&e.root, "t1", &[p("a.txt"), p("b.txt")])).unwrap();
    assert_eq!(a.id, b.id);
    assert_eq!(b.recorded, ["b.txt"]);
    fs::write(e.root.join("a.txt"), "v3").unwrap();
    after(&mut e, "t1", &[p("a.txt"), p("b.txt")]);
    e.store.restore(a.id, &RestoreOpts::default()).unwrap();
    assert_eq!(fs::read_to_string(e.root.join("a.txt")).unwrap(), "v1");
    let c = e.store.snapshot_before_edit(&req(&e.root, "t2", &[p("a.txt")])).unwrap();
    assert_ne!(c.id, a.id);
    assert_eq!(e.store.list(&Filter::default()).unwrap().len(), 2);
}

#[test]
fn dedup_stores_identical_content_once() {
    let mut e = env(Config::default());
    for (i, n) in ["x", "y", "z"].iter().enumerate() {
        fs::write(e.root.join(n), "same bytes same bytes").unwrap();
        e.store.snapshot_before_edit(&req(&e.root, &format!("t{i}"), &[p(n)])).unwrap();
    }
    assert_eq!(e.store.total_bytes().unwrap(), "same bytes same bytes".len() as u64);
    let objs: usize = walk(&e.root.parent().unwrap().join("store/objects"));
    assert_eq!(objs, 1);
}
fn walk(p: &Path) -> usize {
    fs::read_dir(p).unwrap().flatten().map(|e| if e.path().is_dir() { walk(&e.path()) } else { 1 }).sum()
}

#[test]
fn rejects_escape_symlinks_and_oversize() {
    let mut e = env(Config { max_file_bytes: 10, ..Default::default() });
    let outside = e.root.parent().unwrap().join("secret.txt");
    fs::write(&outside, "secret").unwrap();
    fs::write(e.root.join("big.txt"), "0123456789ABC").unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, e.root.join("link.txt")).unwrap();
        fs::create_dir_all(e.root.parent().unwrap().join("elsewhere")).unwrap();
        std::os::unix::fs::symlink(e.root.parent().unwrap().join("elsewhere"), e.root.join("sdir")).unwrap();
    }
    let paths = [p("../secret.txt"), outside.clone(), p("big.txt"), p("link.txt"), p("sdir/f.txt"), p("/etc/passwd")];
    let out = e.store.snapshot_before_edit(&req(&e.root, "t1", &paths)).unwrap();
    assert!(out.recorded.is_empty(), "{out:?}");
    // skipped files that exist in the workspace still get an explicit Skipped entry
    let d = e.store.get(out.id).unwrap();
    assert!(d.entries.iter().any(|x| x.path == "big.txt" && x.state == EntryState::Skipped));
    let reasons: Vec<&str> = out.skipped.iter().map(|s| s.reason.as_str()).collect();
    assert!(reasons.iter().filter(|r| **r == "outside workspace or contains '..'").count() == 3, "{reasons:?}");
    assert!(reasons.iter().any(|r| r.starts_with("larger than")));
    #[cfg(unix)]
    {
        assert!(reasons.contains(&"symlink"));
        assert!(reasons.contains(&"symlink escapes workspace"));
    }
    assert_eq!(fs::read_to_string(&outside).unwrap(), "secret");
}

#[test]
fn restore_refuses_symlink_swapped_in_after_snapshot() {
    let mut e = env(Config::default());
    fs::create_dir_all(e.root.join("d")).unwrap();
    fs::write(e.root.join("d/f.txt"), "orig").unwrap();
    let s = e.store.snapshot_before_edit(&req(&e.root, "t1", &[p("d/f.txt")])).unwrap();
    after(&mut e, "t1", &[p("d/f.txt")]);
    #[cfg(unix)]
    {
        let elsewhere = e.root.parent().unwrap().join("elsewhere");
        fs::create_dir_all(&elsewhere).unwrap();
        fs::remove_dir_all(e.root.join("d")).unwrap();
        std::os::unix::fs::symlink(&elsewhere, e.root.join("d")).unwrap();
        let rep = e.store.restore(s.id, &RestoreOpts::default()).unwrap();
        assert!(rep.restored.is_empty());
        assert_eq!(rep.skipped[0].reason, "symlink escapes workspace");
        assert!(!elsewhere.join("f.txt").exists());
    }
    let _ = s;
}

#[test]
fn restore_subset_and_corrupt_object_is_skipped() {
    let mut e = env(Config::default());
    fs::write(e.root.join("a"), "A").unwrap();
    fs::write(e.root.join("b"), "B").unwrap();
    let s = e.store.snapshot_before_edit(&req(&e.root, "t1", &[p("a"), p("b")])).unwrap();
    fs::write(e.root.join("a"), "A2").unwrap();
    fs::write(e.root.join("b"), "B2").unwrap();
    after(&mut e, "t1", &[p("a"), p("b")]);
    let rep = e.store.restore(s.id, &RestoreOpts { paths: Some(vec![p("a")]), ..Default::default() }).unwrap();
    assert_eq!(rep.restored, ["a"]);
    assert_eq!(fs::read_to_string(e.root.join("b")).unwrap(), "B2");
    let detail = e.store.get(s.id).unwrap();
    let hb = detail.entries.iter().find(|x| x.path == "b").unwrap().hash.clone().unwrap();
    let obj = e.root.parent().unwrap().join("store/objects").join(&hb[..2]).join(&hb[2..]);
    fs::write(obj, "tampered").unwrap();
    let rep = e.store.restore(s.id, &RestoreOpts::default()).unwrap();
    assert_eq!(rep.skipped[0].reason, "object missing or corrupt");
    assert!(!rep.complete());
    assert_eq!(fs::read_to_string(e.root.join("b")).unwrap(), "B2");
}

#[test]
fn prune_retention_then_size_cap_then_gc() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("ws");
    fs::create_dir_all(&root).unwrap();
    let now = std::sync::Arc::new(std::sync::atomic::AtomicI64::new(0));
    let n2 = now.clone();
    let mut store = SnapshotStore::open(&d.path().join("st"), Config { retention_days: 30, max_bytes: 250, max_file_bytes: 1000, ..Default::default() }).unwrap().with_clock(move || n2.load(std::sync::atomic::Ordering::SeqCst));
    let day = 86_400_000i64;
    let mut ids = vec![];
    for (i, age_days) in [40i64, 20, 10, 5, 1].iter().enumerate() {
        now.store(100 * day - age_days * day, std::sync::atomic::Ordering::SeqCst);
        fs::write(root.join("f"), format!("{i}").repeat(100)).unwrap();
        ids.push(store.snapshot_before_edit(&SnapshotRequest { session_id: "s", turn_id: &format!("t{i}"), workspace_root: &root, paths: &[p("f")], label: None }).unwrap().id);
    }
    now.store(100 * day, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(store.total_bytes().unwrap(), 500);
    let rep = store.prune().unwrap();
    // 40d removed by retention; remaining 4x100=400 > 250 -> drop oldest (20d, 10d) -> 200
    assert_eq!(rep.snapshots_removed, 3);
    assert_eq!(rep.objects_removed, 3);
    assert_eq!(rep.bytes_freed, 300);
    assert_eq!(store.total_bytes().unwrap(), 200);
    let left: Vec<_> = store.list(&Filter::default()).unwrap().into_iter().map(|s| s.id).collect();
    assert_eq!(left, [ids[4], ids[3]]);
    assert!(matches!(store.get(ids[0]), Err(Error::NotFound(_))));
    assert_eq!(store.prune().unwrap(), PruneReport::default());
}

#[test]
fn prune_sweeps_orphan_object_files_and_keeps_shared_objects() {
    let mut e = env(Config::default());
    fs::write(e.root.join("a"), "shared").unwrap();
    let s1 = e.store.snapshot_before_edit(&req(&e.root, "t1", &[p("a")])).unwrap();
    e.store.snapshot_before_edit(&req(&e.root, "t2", &[p("a")])).unwrap();
    let orphan = e.root.parent().unwrap().join("store/objects/ff");
    fs::create_dir_all(&orphan).unwrap();
    fs::write(orphan.join("deadbeef"), "junk").unwrap();
    assert!(e.store.delete_snapshot(s1.id).unwrap());
    let rep = e.store.prune().unwrap();
    assert_eq!(rep.objects_removed, 1); // only the orphan; "shared" still referenced by t2
    assert_eq!(e.store.total_bytes().unwrap(), 6);
}

#[test]
fn list_filters_by_session_since_and_limit() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("ws");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("f"), "x").unwrap();
    let t = std::sync::Arc::new(std::sync::atomic::AtomicI64::new(0));
    let t2 = t.clone();
    let mut st = SnapshotStore::open(&d.path().join("st"), Config::default()).unwrap().with_clock(move || t2.load(std::sync::atomic::Ordering::SeqCst));
    for (i, sess) in ["a", "b", "a"].iter().enumerate() {
        t.store(i as i64 * 10, std::sync::atomic::Ordering::SeqCst);
        st.snapshot_before_edit(&SnapshotRequest { session_id: sess, turn_id: &format!("t{i}"), workspace_root: &root, paths: &[p("f")], label: Some("lbl") }).unwrap();
    }
    assert_eq!(st.list(&Filter { session_id: Some("a"), ..Default::default() }).unwrap().len(), 2);
    assert_eq!(st.list(&Filter { since_ms: Some(10), ..Default::default() }).unwrap().len(), 2);
    let l = st.list(&Filter { limit: Some(1), ..Default::default() }).unwrap();
    assert_eq!(l.len(), 1);
    assert_eq!(l[0].ts_ms, 20);
    assert_eq!(l[0].label.as_deref(), Some("lbl"));
    assert_eq!(l[0].files, 1);
}

#[cfg(unix)]
#[test]
fn file_mode_is_restored() {
    use std::os::unix::fs::PermissionsExt;
    let mut e = env(Config::default());
    fs::write(e.root.join("run.sh"), "#!/bin/sh").unwrap();
    fs::set_permissions(e.root.join("run.sh"), fs::Permissions::from_mode(0o755)).unwrap();
    let s = e.store.snapshot_before_edit(&req(&e.root, "t1", &[p("run.sh")])).unwrap();
    fs::write(e.root.join("run.sh"), "x").unwrap();
    fs::set_permissions(e.root.join("run.sh"), fs::Permissions::from_mode(0o600)).unwrap();
    after(&mut e, "t1", &[p("run.sh")]);
    e.store.restore(s.id, &RestoreOpts::default()).unwrap();
    assert_eq!(fs::metadata(e.root.join("run.sh")).unwrap().permissions().mode() & 0o777, 0o755);
}

#[test]
fn dirty_check_conflicts_without_force_and_overwrites_with_force() {
    let mut e = env(Config::default());
    fs::write(e.root.join("a"), "orig").unwrap();
    fs::write(e.root.join("b"), "orig-b").unwrap();
    let paths = [p("a"), p("b"), p("new")];
    let s = e.store.snapshot_before_edit(&req(&e.root, "t1", &paths)).unwrap();
    fs::write(e.root.join("a"), "agent edit").unwrap();
    fs::write(e.root.join("b"), "agent edit b").unwrap();
    fs::write(e.root.join("new"), "agent created").unwrap();
    after(&mut e, "t1", &paths);
    // user touches two files after the agent finished
    fs::write(e.root.join("a"), "user typed more").unwrap();
    fs::write(e.root.join("new"), "user edited new").unwrap();
    let dry = e.store.restore(s.id, &RestoreOpts { dry_run: true, ..Default::default() }).unwrap();
    assert_eq!(dry.would_restore, ["b"]);
    let c: Vec<&str> = dry.conflicts.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(c, ["a", "new"]);
    assert!(!dry.complete());
    let rep = e.store.restore(s.id, &RestoreOpts::default()).unwrap();
    assert_eq!(rep.restored, ["b"]);
    assert_eq!(fs::read_to_string(e.root.join("a")).unwrap(), "user typed more");
    assert_eq!(fs::read_to_string(e.root.join("new")).unwrap(), "user edited new");
    let forced = e.store.restore(s.id, &RestoreOpts { force: true, ..Default::default() }).unwrap();
    assert_eq!(forced.restored, ["a"]);
    assert_eq!(forced.deleted, ["new"]);
    assert!(forced.complete());
    assert_eq!(fs::read_to_string(e.root.join("a")).unwrap(), "orig");
}

#[test]
fn restore_without_recorded_after_state_needs_force() {
    let mut e = env(Config::default());
    fs::write(e.root.join("a"), "orig").unwrap();
    let s = e.store.snapshot_before_edit(&req(&e.root, "t1", &[p("a")])).unwrap();
    fs::write(e.root.join("a"), "edited").unwrap();
    let rep = e.store.restore(s.id, &RestoreOpts::default()).unwrap();
    assert!(rep.restored.is_empty());
    assert!(rep.conflicts[0].reason.contains("not recorded"));
    assert_eq!(fs::read_to_string(e.root.join("a")).unwrap(), "edited");
    e.store.restore(s.id, &RestoreOpts { force: true, ..Default::default() }).unwrap();
    assert_eq!(fs::read_to_string(e.root.join("a")).unwrap(), "orig");
}

#[test]
fn tombstone_when_agent_deleted_file_after_state_is_deleted() {
    let mut e = env(Config::default());
    fs::write(e.root.join("gone"), "precious").unwrap();
    let s = e.store.snapshot_before_edit(&req(&e.root, "t1", &[p("gone")])).unwrap();
    fs::remove_file(e.root.join("gone")).unwrap();
    after(&mut e, "t1", &[p("gone")]);
    assert_eq!(e.store.get(s.id).unwrap().entries[0].after_hash, None);
    let rep = e.store.restore(s.id, &RestoreOpts::default()).unwrap();
    assert_eq!(rep.restored, ["gone"]);
    assert_eq!(fs::read_to_string(e.root.join("gone")).unwrap(), "precious");
}

#[test]
fn binary_files_are_byte_exact() {
    let mut e = env(Config::default());
    let bytes: Vec<u8> = (0..=255u8).chain([0, 0, 13, 10, 26, 255, 0]).collect();
    fs::write(e.root.join("bin.dat"), &bytes).unwrap();
    let s = e.store.snapshot_before_edit(&req(&e.root, "t1", &[p("bin.dat")])).unwrap();
    fs::write(e.root.join("bin.dat"), [1u8, 2, 3]).unwrap();
    after(&mut e, "t1", &[p("bin.dat")]);
    e.store.restore(s.id, &RestoreOpts::default()).unwrap();
    assert_eq!(fs::read(e.root.join("bin.dat")).unwrap(), bytes);
}

#[test]
fn skipped_entries_make_restore_incomplete_never_silent_success() {
    let mut e = env(Config { max_file_bytes: 4, ..Default::default() });
    fs::write(e.root.join("small"), "ok").unwrap();
    fs::write(e.root.join("huge"), "too large for the cap").unwrap();
    let paths = [p("small"), p("huge")];
    let s = e.store.snapshot_before_edit(&req(&e.root, "t1", &paths)).unwrap();
    assert_eq!(s.recorded, ["small"]);
    assert_eq!(s.skipped.len(), 1);
    fs::write(e.root.join("small"), "x").unwrap();
    fs::write(e.root.join("huge"), "edited").unwrap();
    after(&mut e, "t1", &paths);
    let rep = e.store.restore(s.id, &RestoreOpts::default()).unwrap();
    assert_eq!(rep.restored, ["small"]);
    assert_eq!(rep.skipped.len(), 1);
    assert!(rep.skipped[0].reason.starts_with("not captured: larger than"));
    assert!(!rep.complete());
    assert_eq!(fs::read_to_string(e.root.join("huge")).unwrap(), "edited");
    assert_eq!(e.store.list(&Filter::default()).unwrap()[0].files, 2);
}

#[test]
fn dotdot_is_rejected_even_when_it_stays_inside() {
    let mut e = env(Config::default());
    fs::create_dir_all(e.root.join("d")).unwrap();
    fs::write(e.root.join("a"), "x").unwrap();
    let out = e.store.snapshot_before_edit(&req(&e.root, "t1", &[p("d/../a"), e.root.join("d/../a")])).unwrap();
    assert!(out.recorded.is_empty());
    assert_eq!(out.skipped.len(), 2);
}

#[cfg(unix)]
#[test]
fn in_root_directory_symlink_is_allowed_but_escaping_one_is_not() {
    let mut e = env(Config::default());
    fs::create_dir_all(e.root.join("real")).unwrap();
    fs::write(e.root.join("real/f"), "inside").unwrap();
    std::os::unix::fs::symlink(e.root.join("real"), e.root.join("alias")).unwrap();
    let out = e.store.snapshot_before_edit(&req(&e.root, "t1", &[p("alias/f")])).unwrap();
    assert_eq!(out.recorded, ["alias/f"]);
}
