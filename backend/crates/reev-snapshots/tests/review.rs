use reev_snapshots::*;
use std::path::{Path, PathBuf};
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git")
        .arg("-C").arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main"])
        .args(args).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).to_string()
}
fn w(root: &Path, rel: &str, s: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, s).unwrap();
}
fn store(dir: &Path) -> SnapshotStore {
    SnapshotStore::open(&dir.join("snap"), Config::default()).unwrap()
}
fn sha(s: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(s))
}
fn repo() -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let ws = d.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    git(&ws, &["init", "-q"]);
    w(&ws, ".gitignore", "ignored/\n*.log\n");
    w(&ws, "a.txt", "one\ntwo\nthree\n");
    w(&ws, "keep.txt", "keep\n");
    w(&ws, "old_name.txt", "this file will be renamed with enough content\nline2\n");
    w(&ws, "gone.txt", "bye\n");
    w(&ws, "ملف.txt", "مرحبا\n");
    git(&ws, &["add", "-A"]);
    git(&ws, &["commit", "-q", "-m", "init"]);
    (d, ws)
}
fn by<'a>(f: &'a TurnFiles, p: &str) -> &'a FileEntry {
    f.files.iter().find(|e| e.path == p).unwrap_or_else(|| panic!("{p} not in {:?}", f.files.iter().map(|e| &e.path).collect::<Vec<_>>()))
}

#[test]
fn snapshot_only_turn_without_trees() {
    let d = tempfile::tempdir().unwrap();
    let ws = d.path().join("ws");
    w(&ws, "a.txt", "one\ntwo\nthree\n");
    w(&ws, "del.txt", "x\ny\n");
    let mut s = store(d.path());
    let paths: Vec<PathBuf> = ["a.txt", "new.txt", "del.txt"].iter().map(PathBuf::from).collect();
    s.snapshot_before_edit(&SnapshotRequest { session_id: "s", turn_id: "t1", workspace_root: &ws, paths: &paths, label: None }).unwrap();
    w(&ws, "a.txt", "one\nTWO\nthree\nfour\n");
    w(&ws, "new.txt", "n1\nn2\n");
    std::fs::remove_file(ws.join("del.txt")).unwrap();
    s.record_after_edit("s", "t1", &ws, &paths).unwrap();
    let f = s.turn_files(&TurnSel::new("t1")).unwrap();
    assert!(!f.has_git_repo);
    assert_eq!(f.bash_detection, BashDetection::None);
    assert!(f.notes.iter().any(|n| n.contains("not detected")));
    assert_eq!(f.workspace_path, ws.to_string_lossy());
    let a = by(&f, "a.txt");
    assert_eq!((a.status, a.added, a.removed, a.source, a.counts_known), (FileStatus::Modified, 2, 1, ChangeSource::Snapshot, true));
    assert_eq!(a.pre_hash.as_deref(), Some(sha(b"one\ntwo\nthree\n").as_str()));
    assert_eq!(a.post_hash.as_deref(), Some(sha(b"one\nTWO\nthree\nfour\n").as_str()));
    let n = by(&f, "new.txt");
    assert_eq!((n.status, n.added, n.removed, n.pre_hash.clone(), n.pre_exists), (FileStatus::Added, 2, 0, None, false));
    let dl = by(&f, "del.txt");
    assert_eq!((dl.status, dl.added, dl.removed, dl.post_hash.clone()), (FileStatus::Deleted, 0, 2, None));
    // diff and pre-image
    let d1 = s.file_diff(&TurnSel::new("t1"), "a.txt").unwrap().diff;
    assert!(d1.starts_with("diff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/a.txt\n@@"), "{d1}");
    assert!(d1.contains("-two\n+TWO\n") && d1.contains("+four\n"), "{d1}");
    let d2 = s.file_diff(&TurnSel::new("t1"), "new.txt").unwrap().diff;
    assert!(d2.contains("new file mode") && d2.contains("--- /dev/null\n+++ b/new.txt") && d2.contains("+n1\n+n2\n"), "{d2}");
    let d3 = s.file_diff(&TurnSel::new("t1"), "del.txt").unwrap().diff;
    assert!(d3.contains("deleted file mode") && d3.contains("+++ /dev/null") && d3.contains("-x\n-y\n"), "{d3}");
    let p = s.file_pre_image(&TurnSel::new("t1"), "a.txt").unwrap();
    assert_eq!((p.existed, p.content.clone()), (true, b"one\ntwo\nthree\n".to_vec()));
    assert_eq!(p.content_base64(), "b25lCnR3bwp0aHJlZQo=");
    let p = s.file_pre_image(&TurnSel::new("t1"), "new.txt").unwrap();
    assert_eq!((p.existed, p.content.len()), (false, 0));
    // no-op edit (same content) is not a change
    w(&ws, "a.txt", "one\ntwo\nthree\n");
    s.record_after_edit("s", "t1", &ws, &["a.txt".into()]).unwrap();
    assert!(s.turn_files(&TurnSel::new("t1")).unwrap().files.iter().all(|e| e.path != "a.txt"));
}

#[test]
fn git_temp_tree_finds_bash_changes_without_touching_the_repo() {
    let (d, ws) = repo();
    let mut s = store(d.path());
    let status0 = git(&ws, &["status", "--porcelain=v1", "-uall"]);
    let refs0 = git(&ws, &["for-each-ref"]);
    let b = s.begin_turn("s", "t2", &ws).unwrap();
    assert_eq!(b.detection, BashDetection::Git);
    // "bash" changes
    w(&ws, "a.txt", "one\nTWO\nthree\n");
    w(&ws, "fresh.txt", "brand\nnew\n");
    w(&ws, "ignored/x.txt", "ignored\n");
    w(&ws, "debug.log", "log\n");
    std::fs::remove_file(ws.join("gone.txt")).unwrap();
    std::fs::rename(ws.join("old_name.txt"), ws.join("sub_dir_new.txt")).unwrap();
    w(&ws, "ملف.txt", "مرحبا\nعالم\n");
    w(&ws, "bin.dat", "ab\0cd");
    git(&ws, &["add", "a.txt"]); // staging state must survive
    let staged_before = git(&ws, &["status", "--porcelain=v1", "-uall"]);
    assert!(staged_before.contains("M  a.txt"));
    assert!(s.end_turn("s", "t2").unwrap());
    let f = s.turn_files(&TurnSel::new("t2")).unwrap();
    assert!(f.has_git_repo);
    assert_eq!(f.bash_detection, BashDetection::Git);
    let names: Vec<_> = f.files.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(names, vec!["a.txt", "bin.dat", "fresh.txt", "gone.txt", "sub_dir_new.txt", "ملف.txt"], "{names:?}");
    assert!(f.files.iter().all(|e| e.source == ChangeSource::Bash));
    let a = by(&f, "a.txt");
    assert_eq!((a.status, a.added, a.removed), (FileStatus::Modified, 1, 1));
    assert_eq!(a.pre_hash.as_deref(), Some(sha(b"one\ntwo\nthree\n").as_str()));
    assert_eq!(a.post_hash.as_deref(), Some(sha(b"one\nTWO\nthree\n").as_str()));
    assert!(a.pre_available);
    assert_eq!(by(&f, "fresh.txt").status, FileStatus::Added);
    assert_eq!(by(&f, "gone.txt").status, FileStatus::Deleted);
    let r = by(&f, "sub_dir_new.txt");
    assert_eq!((r.status, r.old_path.as_deref(), r.added, r.removed), (FileStatus::Renamed, Some("old_name.txt"), 0, 0));
    assert_eq!(by(&f, "bin.dat").status, FileStatus::Binary);
    assert_eq!(by(&f, "ملف.txt").added, 1);
    // diff + pre-image come from the frozen trees
    let d1 = s.file_diff(&TurnSel::new("t2"), "a.txt").unwrap().diff;
    assert!(d1.contains("-two\n+TWO\n"), "{d1}");
    let d2 = s.file_diff(&TurnSel::new("t2"), "sub_dir_new.txt").unwrap().diff;
    assert!(d2.contains("rename from old_name.txt") && d2.contains("rename to sub_dir_new.txt"), "{d2}");
    assert!(s.file_diff(&TurnSel::new("t2"), "old_name.txt").is_ok(), "old path also resolves");
    assert!(s.file_diff(&TurnSel::new("t2"), "bin.dat").unwrap().diff.contains("Binary files /dev/null and b/bin.dat differ"));
    assert_eq!(s.file_pre_image(&TurnSel::new("t2"), "gone.txt").unwrap().content, b"bye\n");
    assert_eq!(s.file_pre_image(&TurnSel::new("t2"), "sub_dir_new.txt").unwrap().content, b"this file will be renamed with enough content\nline2\n");
    assert_eq!(git(&ws, &["status", "--porcelain=v1", "-uall"]), staged_before);
    // the frozen end tree wins over later edits
    w(&ws, "a.txt", "changed again after the turn\n");
    assert_eq!(s.turn_files(&TurnSel::new("t2")).unwrap().files.iter().find(|e| e.path == "a.txt").unwrap().post_hash.as_deref(), Some(sha(b"one\nTWO\nthree\n").as_str()));
    // user's repo: no branch, no staged change lost, only hidden refs added
    assert!(status0.is_empty());
    let refs1 = git(&ws, &["for-each-ref"]);
    let new_refs: Vec<_> = refs1.lines().filter(|l| !refs0.contains(l)).collect();
    assert_eq!(new_refs.len(), 2, "{refs1}");
    assert!(new_refs.iter().all(|l| l.contains("refs/reev/turns/")));
    assert_eq!(git(&ws, &["branch", "--list"]).trim(), "* main");
    assert!(!ws.join(".git/index.lock").exists());
}

#[test]
fn snapshot_entries_win_and_head_moves_are_git_source() {
    let (d, ws) = repo();
    let mut s = store(d.path());
    s.begin_turn("s", "t3", &ws).unwrap();
    s.snapshot_before_edit(&SnapshotRequest { session_id: "s", turn_id: "t3", workspace_root: &ws, paths: &["a.txt".into()], label: None }).unwrap();
    w(&ws, "a.txt", "edited by tool\n");
    s.record_after_edit("s", "t3", &ws, &["a.txt".into()]).unwrap();
    w(&ws, "keep.txt", "committed by bash\n");
    git(&ws, &["commit", "-q", "-am", "mid-turn commit"]); // commits a.txt and keep.txt; HEAD moves
    w(&ws, "gone.txt", "uncommitted bash edit\n");
    s.end_turn("s", "t3").unwrap();
    let f = s.turn_files(&TurnSel::new("t3")).unwrap();
    assert_eq!(f.files.len(), 3, "{:?}", f.files);
    assert_eq!(by(&f, "a.txt").source, ChangeSource::Snapshot, "tool edit is attributed to the snapshot even though it was committed");
    assert_eq!(by(&f, "keep.txt").source, ChangeSource::Git);
    assert_eq!(by(&f, "gone.txt").source, ChangeSource::Bash);
}

#[test]
fn live_end_tree_when_turn_not_ended() {
    let (d, ws) = repo();
    let mut s = store(d.path());
    s.begin_turn("s", "t4", &ws).unwrap();
    assert!(s.turn_files(&TurnSel::new("t4")).unwrap().files.is_empty());
    w(&ws, "keep.txt", "live\n");
    let f = s.turn_files(&TurnSel::new("t4")).unwrap();
    assert_eq!(f.files.len(), 1);
    assert_eq!(f.files[0].source, ChangeSource::Bash);
    assert!(f.turn.tree_captured);
}

#[test]
fn no_git_manifest_detection_and_its_limits() {
    let d = tempfile::tempdir().unwrap();
    let ws = d.path().join("ws");
    w(&ws, "a.txt", "one\ntwo\n");
    w(&ws, "b.txt", "bee\n");
    w(&ws, "node_modules/x/index.js", "ignored\n");
    w(&ws, "same.txt", "same\n");
    let mut s = store(d.path());
    assert_eq!(s.begin_turn("s", "t5", &ws).unwrap().detection, BashDetection::Manifest);
    w(&ws, "a.txt", "one\ntwo\nthree\n");
    w(&ws, "c.txt", "see\nsee\n");
    w(&ws, "node_modules/x/index.js", "still ignored\n");
    std::fs::remove_file(ws.join("b.txt")).unwrap();
    s.end_turn("s", "t5").unwrap();
    let f = s.turn_files(&TurnSel::new("t5")).unwrap();
    assert!(!f.has_git_repo);
    assert_eq!(f.bash_detection, BashDetection::Manifest);
    let names: Vec<_> = f.files.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(names, vec!["a.txt", "b.txt", "c.txt"]);
    let a = by(&f, "a.txt");
    assert_eq!((a.status, a.source, a.pre_available, a.counts_known, a.pre_hash.clone()), (FileStatus::Modified, ChangeSource::Bash, false, false, Some(sha(b"one\ntwo\n"))));
    let c = by(&f, "c.txt");
    assert_eq!((c.status, c.added, c.counts_known), (FileStatus::Added, 2, true));
    let b = by(&f, "b.txt");
    assert_eq!((b.status, b.pre_hash.clone(), b.pre_available, b.counts_known), (FileStatus::Deleted, Some(sha(b"bee\n")), false, false));
    assert!(matches!(s.file_pre_image(&TurnSel::new("t5"), "a.txt"), Err(Error::Unavailable(_))));
    assert!(matches!(s.file_diff(&TurnSel::new("t5"), "a.txt"), Err(Error::Unavailable(_))));
    assert!(s.file_diff(&TurnSel::new("t5"), "c.txt").unwrap().diff.contains("+see\n"));
    // exact-content rename is recognised without git
    let mut s2 = store(&d.path().join("x"));
    w(&ws, "keep_me.txt", "a long enough body to be unique\n");
    s2.begin_turn("s", "t6", &ws).unwrap();
    std::fs::rename(ws.join("keep_me.txt"), ws.join("moved.txt")).unwrap();
    let f = s2.turn_files(&TurnSel::new("t6")).unwrap();
    let m = by(&f, "moved.txt");
    assert_eq!((m.status, m.old_path.as_deref()), (FileStatus::Renamed, Some("keep_me.txt")));
}

#[test]
fn turn_mapping_selection_and_errors() {
    let d = tempfile::tempdir().unwrap();
    let ws1 = d.path().join("w1");
    let ws2 = d.path().join("w2");
    w(&ws1, "x", "1");
    w(&ws2, "y", "2");
    let mut s = store(d.path());
    let mut tick = 0;
    for (sess, ws, f) in [("sA", &ws1, "x"), ("sB", &ws2, "y")] {
        tick += 1000;
        let mut s2 = SnapshotStore::open(&d.path().join("snap"), Config::default()).unwrap().with_clock(move || tick);
        s2.snapshot_before_edit(&SnapshotRequest { session_id: sess, turn_id: "shared", workspace_root: ws, paths: &[f.into()], label: None }).unwrap();
    }
    let _ = &mut s;
    let m = s.find_turn("shared").unwrap();
    assert_eq!(m.iter().map(|t| t.session_id.as_str()).collect::<Vec<_>>(), vec!["sB", "sA"], "newest first");
    assert_eq!(m[0].workspace_root, ws2.to_string_lossy());
    let f = s.turn_files(&TurnSel::new("shared")).unwrap();
    assert_eq!((f.turn.session_id.as_str(), f.other_sessions.clone()), ("sB", vec!["sA".to_string()]));
    let f = s.turn_files(&TurnSel::new("shared").session("sA")).unwrap();
    assert_eq!(f.workspace_path, ws1.to_string_lossy());
    assert!(matches!(s.turn_files(&TurnSel::new("nope")), Err(Error::NoSuchTurn(_))));
    assert!(matches!(s.turn_files(&TurnSel::new("shared").session("zzz")), Err(Error::NoSuchTurn(_))));
    for p in ["../x", "/etc/passwd", "nope.txt", ""] {
        assert!(matches!(s.file_diff(&TurnSel::new("shared"), p), Err(Error::NoSuchFile(_))), "{p}");
        assert!(matches!(s.file_pre_image(&TurnSel::new("shared"), p), Err(Error::NoSuchFile(_))), "{p}");
    }
}

#[test]
fn prune_removes_turn_rows_and_hidden_refs() {
    let (d, ws) = repo();
    let mut s = SnapshotStore::open(&d.path().join("snap"), Config { retention_days: 1, ..Config::default() }).unwrap().with_clock(|| 0);
    s.begin_turn("s", "old", &ws).unwrap();
    s.end_turn("s", "old").unwrap();
    assert_eq!(git(&ws, &["for-each-ref", "refs/reev"]).lines().count(), 2);
    let mut s = SnapshotStore::open(&d.path().join("snap"), Config { retention_days: 1, ..Config::default() }).unwrap().with_clock(|| 3 * 86_400_000);
    s.prune().unwrap();
    assert_eq!(git(&ws, &["for-each-ref", "refs/reev"]).lines().count(), 0);
    assert!(s.find_turn("old").unwrap().is_empty());
}

#[test]
fn trait_object_is_usable() {
    let d = tempfile::tempdir().unwrap();
    let s = store(d.path());
    let r: &dyn SnapshotsRead = &s;
    assert!(r.find_turn("none").unwrap().is_empty());
    assert!(r.latest_turn("none").unwrap().is_none());
}

#[test]
fn latest_turn_returns_newest_for_session() {
    let d = tempfile::tempdir().unwrap();
    let ws = d.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    git(&ws, &["init", "-q"]);
    let mut s = store(d.path());
    s.begin_turn("s1", "turn-1", &ws).unwrap();
    s.end_turn("s1", "turn-1").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2));
    s.begin_turn("s1", "turn-2", &ws).unwrap();
    s.end_turn("s1", "turn-2").unwrap();
    s.begin_turn("s2", "turn-9", &ws).unwrap();
    s.end_turn("s2", "turn-9").unwrap();
    let t = s.latest_turn("s1").unwrap().expect("latest");
    assert_eq!(t.turn_id, "turn-2");
    assert!(s.latest_turn("s2").unwrap().is_some());
    assert!(s.latest_turn("nope").unwrap().is_none());
}
