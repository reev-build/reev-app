use std::path::Path;
use std::process::Command;

fn git(d: &Path, args: &[&str], idx: Option<&Path>) -> String {
    let mut c = Command::new("git");
    c.arg("-C").arg(d).args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "core.quotepath=false"]).args(args);
    if let Some(i) = idx { c.env("GIT_INDEX_FILE", i); }
    let o = c.output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}
fn w(r: &Path, p: &str, s: &str) { let f = r.join(p); std::fs::create_dir_all(f.parent().unwrap()).unwrap(); std::fs::write(f, s).unwrap(); }
fn cli_tree(ws: &Path, tmp: &Path) -> String {
    let idx = tmp.join("idx");
    let _ = std::fs::remove_file(&idx);
    let _ = Command::new("git").arg("-C").arg(ws).args(["read-tree", "HEAD"]).env("GIT_INDEX_FILE", &idx).output();
    git(ws, &["add", "-A", "--", "."], Some(&idx));
    git(ws, &["write-tree"], Some(&idx))
}

fn repo() -> (tempfile::TempDir, std::path::PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let ws = d.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    git(&ws, &["init", "-q"], None);
    w(&ws, ".gitignore", "ignored/\n*.log\n");
    w(&ws, "a.txt", "one\ntwo\n");
    w(&ws, "src/deep/mod.rs", "fn main() {}\n");
    w(&ws, "ملف.txt", "مرحبا\n");
    w(&ws, "gone.txt", "bye\n");
    w(&ws, "ignored/tracked.txt", "tracked although ignored\n");
    git(&ws, &["add", "-A"], None);
    git(&ws, &["add", "-f", "ignored/tracked.txt"], None);
    git(&ws, &["commit", "-q", "-m", "init"], None);
    (d, ws)
}

#[test]
fn gix_tree_equals_git_cli_tree_and_diff_matches() {
    let (d, ws) = repo();
    let t0 = gix_eval::capture_tree(&ws).unwrap().0;
    assert_eq!(t0, cli_tree(&ws, d.path()), "clean state");
    // modifications of every kind
    w(&ws, "a.txt", "one\nTWO\n");
    w(&ws, "new/dir/f.txt", "new\n");
    w(&ws, "ignored/x.txt", "ignored\n");
    w(&ws, "ignored/tracked.txt", "tracked edit\n");
    w(&ws, "x.log", "log\n");
    std::fs::remove_file(ws.join("gone.txt")).unwrap();
    w(&ws, "run.sh", "#!/bin/sh\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(ws.join("run.sh"), std::fs::Permissions::from_mode(0o755)).unwrap();
        std::os::unix::fs::symlink("a.txt", ws.join("link")).unwrap();
    }
    let t1 = gix_eval::capture_tree(&ws).unwrap().0;
    assert_eq!(t1, cli_tree(&ws, d.path()), "dirty state");
    let mine = gix_eval::diff_trees(&ws, &t0, &t1).unwrap();
    let theirs: Vec<(char, String)> = {
        let mut v: Vec<_> = git(&ws, &["diff-tree", "-r", "--name-status", "--no-renames", &t0, &t1], None).lines().map(|l| { let (s, p) = l.split_once('\t').unwrap(); (s.chars().next().unwrap(), p.to_string()) }).collect();
        v.sort();
        v
    };
    assert_eq!(mine, theirs);
    let oid = git(&ws, &["rev-parse", &format!("{t0}:a.txt")], None);
    assert_eq!(gix_eval::blob(&ws, &oid).unwrap(), b"one\ntwo\n");
    // user's index untouched
    assert!(git(&ws, &["status", "--porcelain"], None).contains("M a.txt"));
}

#[test]
fn subdirectory_scope_and_unborn_repo() {
    let d = tempfile::tempdir().unwrap();
    let ws = d.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    git(&ws, &["init", "-q"], None);
    w(&ws, "pkg/a.txt", "a\n");
    w(&ws, "other/b.txt", "b\n");
    let sub = ws.join("pkg");
    let t = gix_eval::capture_tree(&sub).unwrap().0;
    assert_eq!(t, cli_tree(&sub, d.path()));
}
